package com.mali2.inspector

import android.Manifest
import android.annotation.SuppressLint
import android.bluetooth.BluetoothDevice
import android.bluetooth.BluetoothManager
import android.bluetooth.BluetoothProfile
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
import java.net.SocketTimeoutException
import java.util.concurrent.Executors

/**
 * The only control channel to the earbuds. Screen, widget, tile and service share one open socket,
 * so most commands skip the Bluetooth connection and the protocol handshake.
 */
internal object DeviceLink {
    private const val TIMEOUT_MS = 15_000L
    private const val IDLE_MS = 15_000L
    private const val IDLE_VISIBLE_MS = 180_000L

    private class Link(val address: String, val socket: BluetoothSocket, val session: AncIdentity.Session)

    private val io = Executors.newSingleThreadExecutor()
    private val main = Handler(Looper.getMainLooper())
    @Volatile private var link: Link? = null
    @Volatile private var opening: BluetoothSocket? = null
    private val idle = Runnable { drop() }

    // Last values the earbuds confirmed to this app. Only touched on the main thread.
    var lastMode: AncIdentity.Mode? = null
        private set
    var lastGains: IntArray? = null
        private set
    var listener: (() -> Unit)? = null

    fun allowed(context: Context) = Build.VERSION.SDK_INT < 31 ||
        context.checkSelfPermission(Manifest.permission.BLUETOOTH_CONNECT) == PackageManager.PERMISSION_GRANTED

    private fun outputs(context: Context): List<AudioDeviceInfo> =
        context.getSystemService(AudioManager::class.java).getDevices(AudioManager.GET_DEVICES_OUTPUTS).filter {
            it.type == AudioDeviceInfo.TYPE_BLUETOOTH_A2DP && MainActivity.isMali2Name(it.productName?.toString())
        }

    fun connected(context: Context) = outputs(context).isNotEmpty()

    fun paired(context: Context): List<BluetoothDevice> = if (!allowed(context)) emptyList() else try {
        context.getSystemService(BluetoothManager::class.java)?.adapter?.bondedDevices.orEmpty()
            .filter(MainActivity::isMali2)
    } catch (denied: SecurityException) {
        emptyList()
    }

    /** The Mali 2 that is currently an audio output, or null. */
    fun device(context: Context): BluetoothDevice? {
        val active = outputs(context).ifEmpty { return null }
        val paired = paired(context)
        val known = if (Build.VERSION.SDK_INT < 28) null
        else paired.firstOrNull { device -> active.any { it.address == device.address } }
        return known ?: paired.singleOrNull()
    }

    /** Percentage kept by Android. The method is not public, so every phone may refuse it. */
    @SuppressLint("DiscouragedPrivateApi")
    fun battery(device: BluetoothDevice): Int? = try {
        (BluetoothDevice::class.java.getMethod("getBatteryLevel").invoke(device) as? Int)?.takeIf { it in 0..100 }
    } catch (unavailable: ReflectiveOperationException) {
        null
    }

    /** Asks Android to connect or disconnect the audio profiles. [done] gets false when the phone refuses. */
    fun setAudio(context: Context, device: BluetoothDevice, on: Boolean, done: (Boolean) -> Unit) {
        val adapter = context.getSystemService(BluetoothManager::class.java)?.adapter ?: return done(false)
        val listener = object : BluetoothProfile.ServiceListener {
            override fun onServiceDisconnected(profile: Int) = Unit
            override fun onServiceConnected(profile: Int, proxy: BluetoothProfile) {
                val ok = try {
                    proxy.javaClass.getMethod(if (on) "connect" else "disconnect", BluetoothDevice::class.java)
                        .invoke(proxy, device) == true
                } catch (refused: ReflectiveOperationException) {
                    false
                }
                adapter.closeProfileProxy(profile, proxy)
                if (profile == BluetoothProfile.A2DP) done(ok)
            }
        }
        if (!on) drop()
        val asked = adapter.getProfileProxy(context.applicationContext, listener, BluetoothProfile.A2DP)
        adapter.getProfileProxy(context.applicationContext, listener, BluetoothProfile.HEADSET)
        if (!asked) done(false)
    }

    /** Closes the shared channel. Safe from any thread. */
    fun drop() {
        val old = link
        link = null
        close(old?.socket)
    }

    /** Opens the channel in advance, so that the first command answers at once. */
    fun warm(context: Context) {
        device(context)?.let { run(it, {}) { } }
    }

    /** Runs [action] on the shared channel, away from the main thread. [done] is called on the main thread. */
    fun <T> run(
        device: BluetoothDevice,
        action: (AncIdentity.Session) -> T,
        timeout: Long = TIMEOUT_MS,
        done: (Result<T>) -> Unit
    ) {
        io.execute {
            main.removeCallbacks(idle)
            val result = try {
                Result.success(execute(device, action, timeout))
            } catch (error: IOException) {
                Log.w("DeviceLink", "Control session failed", error)
                Result.failure(error)
            } catch (denied: SecurityException) {
                Result.failure(denied)
            }
            main.post {
                main.removeCallbacks(idle)
                main.postDelayed(idle, if (MainActivity.visible) IDLE_VISIBLE_MS else IDLE_MS)
                done(result)
            }
        }
    }

    private fun <T> execute(device: BluetoothDevice, action: (AncIdentity.Session) -> T, timeout: Long): T {
        var expired = false
        val guard = Runnable {
            expired = true
            close(opening)
            drop()
        }
        main.postDelayed(guard, timeout)
        try {
            val open = link?.takeIf { it.address == device.address && it.socket.isConnected }
            if (open != null) {
                try {
                    return attempt(open, action)
                } catch (failure: AncIdentity.Failure) {
                    throw failure
                } catch (stale: IOException) {
                    if (expired) throw stale
                    // The earbuds closed the idle channel. Open a new one and repeat once.
                }
            }
            val fresh = try {
                connect(device)
            } catch (first: IOException) {
                if (expired || first is AncIdentity.Failure) throw first
                Thread.sleep(250)
                connect(device)
            }
            return attempt(fresh, action)
        } catch (error: IOException) {
            throw if (expired) SocketTimeoutException().apply { initCause(error) } else error
        } finally {
            main.removeCallbacks(guard)
        }
    }

    @SuppressLint("MissingPermission") // run() reports a refused permission to its caller.
    private fun connect(device: BluetoothDevice): Link {
        drop()
        val socket = device.createRfcommSocketToServiceRecord(MainActivity.SPP_UUID)
        opening = socket
        try {
            socket.connect()
            return Link(device.address, socket, AncIdentity.connect(socket.inputStream, socket.outputStream))
                .also { link = it }
        } catch (error: IOException) {
            close(socket)
            throw error
        } finally {
            opening = null
        }
    }

    private fun <T> attempt(open: Link, action: (AncIdentity.Session) -> T): T = try {
        action(open.session)
    } catch (error: IOException) {
        // A refused value leaves the channel in step. Anything else may have lost the sequence.
        val inStep = error is AncIdentity.Failure && error.fault in listOf(
            AncIdentity.Fault.REJECTED, AncIdentity.Fault.GAIN_RANGE, AncIdentity.Fault.PROFILE_RANGE
        )
        if (!inStep) drop()
        throw error
    }

    private fun close(socket: BluetoothSocket?) {
        try {
            socket?.close()
        } catch (ignored: IOException) {
            // Already closed by the earbuds.
        }
    }

    fun setMode(context: Context, device: BluetoothDevice, mode: AncIdentity.Mode, done: (Boolean) -> Unit) =
        run(device, { it.setMode(mode) }) { result ->
            if (result.isSuccess) {
                SavedProfiles.rememberMode(context, device.address, mode)
                confirm(context, mode)
            }
            done(result.isSuccess)
        }

    /** Publishes values confirmed by the earbuds to the screen, the widget and the notification panel. */
    fun confirm(context: Context, mode: AncIdentity.Mode?, gains: IntArray? = null) {
        if (mode != null) lastMode = mode
        if (gains != null) lastGains = gains
        listener?.invoke()
        ProfileService.redraw()
        PanelWidget.update(context)
    }

    /** A new connection starts with unknown values. */
    fun forget() {
        lastMode = null
        lastGains = null
    }
}
