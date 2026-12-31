package com.mali2.inspector

import android.Manifest
import android.app.Activity
import android.app.AlertDialog
import android.app.StatusBarManager
import android.bluetooth.BluetoothA2dp
import android.bluetooth.BluetoothAdapter
import android.bluetooth.BluetoothDevice
import android.bluetooth.BluetoothManager
import android.bluetooth.BluetoothProfile
import android.content.ActivityNotFoundException
import android.content.BroadcastReceiver
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.ActivityInfo
import android.content.pm.PackageManager
import android.graphics.drawable.Icon
import android.media.AudioManager
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.provider.Settings
import android.view.KeyEvent
import android.view.ViewGroup
import android.view.WindowInsets
import android.webkit.JavascriptInterface
import android.webkit.WebResourceResponse
import android.webkit.WebResourceRequest
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.FrameLayout
import org.json.JSONArray
import org.json.JSONException
import org.json.JSONObject
import java.io.IOException
import java.net.SocketTimeoutException
import java.time.Instant
import java.util.UUID
import kotlin.math.abs

/** Android controls and local diagnostics for Kuba Mali 2. */
class MainActivity : Activity() {
    companion object {
        internal val SPP_UUID = UUID.fromString("00001101-0000-1000-8000-00805F9B34FB")
        /** Opens the screen and connects, from the widget and the notification. */
        const val ACTION_LINK = "com.mali2.inspector.LINK"
        private const val REQUEST_CONNECT = 71
        private const val REQUEST_CONNECTION_NOTICE = 72
        private const val REQUEST_SAVE = 73
        private const val EVENT_LIMIT = 420
        /** GitHub refuses addresses longer than about 8 KB. */
        private const val ISSUE_LIMIT = 6500
        private const val PAGE = "file:///android_asset/cuba_v4/index.html"
        private const val ACTION_BATTERY_LEVEL = "android.bluetooth.device.action.BATTERY_LEVEL_CHANGED"
        private const val EXTRA_BATTERY_LEVEL = "android.bluetooth.device.extra.BATTERY_LEVEL"
        private const val BATTERY_REFRESH_MS = 60_000L
        private val devicePattern = Regex(""".*mali\s*2(?:[^0-9].*)?""", RegexOption.IGNORE_CASE)

        private fun bluetoothName(device: BluetoothDevice): String? = try {
            device.name
        } catch (denied: SecurityException) {
            null
        }

        /** True while the main screen is in front and runs its own control sessions. */
        var visible = false
            private set

        fun isMali2Name(name: String?) = name?.matches(devicePattern) == true

        fun isMali2(device: BluetoothDevice) = isMali2Name(bluetoothName(device))
    }

    private val main = Handler(Looper.getMainLooper())
    private val events = ArrayDeque<JSONObject>()
    private val prefs by lazy { getSharedPreferences("cuba_eq_layout", MODE_PRIVATE) }
    private val audio by lazy { getSystemService(AudioManager::class.java) }
    private val adapter get() = getSystemService(BluetoothManager::class.java)?.adapter
    private val cacheEnabled get() = prefs.getBoolean("remember", false)
    private lateinit var mediaCard: MediaCard
    private lateinit var web: WebView
    private val mic by lazy { MicTest(this) { evaluate("kubaMic", it.toString()) } }
    private val micRequest = 812
    private val tone = ToneTest()
    private var ambientRequest = false
    private var levelRequest = false
    private fun startInput() {
        if (levelRequest) {
            levelRequest = false
            return mic.level()
        }
        if (!ambientRequest) return mic.start()
        ambientRequest = false
        val device = target
        if (device == null || !hasConnectPermission() || busy || Build.VERSION.SDK_INT < 31 ||
            confirmedMode !in listOf(AncIdentity.Mode.NORMAL, AncIdentity.Mode.ANC)) {
            evaluate("kubaMic", JSONObject().put("state","noRoute").toString())
            return
        }
        mic.monitor(device.address) { selected ->
            if (target == device && foreground && !disposed && !busy && confirmedMode != selected &&
                confirmedMode in listOf(AncIdentity.Mode.NORMAL, AncIdentity.Mode.ANC)) {
                runAnc("ANC_MODO") {
                    mode(selected)
                    getString(R.string.mode_ok, modeName(selected))
                }
            }
        }
    }
    private var pendingReport: String? = null
    private var foreground = false
    private var disposed = false
    private var pageReady = false
    private var a2dp: BluetoothProfile? = null
    private var profileRequested = false
    private val batteryLevels = mutableMapOf<BluetoothDevice, Int>()
    private var target: BluetoothDevice? = null
    private var confirmedMode: AncIdentity.Mode? = null
    private var gainBits: IntArray? = null
    private var syncAttempts = 0
    private var operation: Operation? = null
    private val busy get() = operation != null
    private var landscape = false
    private var linkAsked = false
    private val retrySync = Runnable { syncConnectedDevice() }
    private val refreshBattery = Runnable {
        updateConnection()
        scheduleBatteryRefresh()
    }

    private val profileListener = object : BluetoothProfile.ServiceListener {
        override fun onServiceConnected(profile: Int, proxy: BluetoothProfile) {
            if (disposed) {
                adapter?.closeProfileProxy(profile, proxy)
                return
            }
            a2dp = proxy
            updateConnection()
        }

        override fun onServiceDisconnected(profile: Int) {
            a2dp = null
            updateConnection()
        }
    }

    private val bluetoothReceiver = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) {
            if (intent.action == BluetoothAdapter.ACTION_STATE_CHANGED) {
                if (!bluetoothEnabled()) {
                    batteryLevels.clear()
                    changeDevice(null)
                }
                updateConnection()
                return
            }
            val device = if (Build.VERSION.SDK_INT >= 33) {
                intent.getParcelableExtra(BluetoothDevice.EXTRA_DEVICE, BluetoothDevice::class.java)
            } else {
                @Suppress("DEPRECATION")
                intent.getParcelableExtra<BluetoothDevice>(BluetoothDevice.EXTRA_DEVICE)
            } ?: return
            if (!isMali2(device)) return
            if (intent.action == ACTION_BATTERY_LEVEL) {
                val level = intent.getIntExtra(EXTRA_BATTERY_LEVEL, -1)
                if (level in 0..100) batteryLevels[device] = level else batteryLevels.remove(device)
                if (foreground && device == target) publish()
                return
            }
            if (intent.getIntExtra(BluetoothProfile.EXTRA_STATE, -1) == BluetoothProfile.STATE_DISCONNECTED) {
                batteryLevels.remove(device)
                if (device == target) changeDevice(null)
                main.post { updateConnection() }
            } else updateConnection()
        }
    }

    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        title = "Kuba Audio"
        pendingReport = state?.getString("pendingReport")
        linkAsked = state == null && intent.action == ACTION_LINK
        mediaCard = MediaCard(audio, main) { payload -> evaluate("kubaMedia", payload) }
        val filter = IntentFilter(BluetoothAdapter.ACTION_STATE_CHANGED).apply {
            addAction(BluetoothA2dp.ACTION_CONNECTION_STATE_CHANGED)
            addAction(ACTION_BATTERY_LEVEL)
        }
        if (Build.VERSION.SDK_INT >= 33) registerReceiver(bluetoothReceiver, filter, RECEIVER_EXPORTED)
        else registerReceiver(bluetoothReceiver, filter)
        // Open the control channel while the page is still loading.
        if (hasConnectPermission()) DeviceLink.warm(this)
        showControls()
        record("APP", "INICIADO", "Android " + Build.VERSION.RELEASE + "; SDK: " + Build.VERSION.SDK_INT)
        ensureConnectPermission()
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        linkAsked = intent.action == ACTION_LINK
    }

    /** Runs once the page is ready and the screen is in front. */
    private fun connectIfAsked() {
        if (!linkAsked || !foreground || !pageReady) return
        linkAsked = false
        if (connectedDevice() == null) connectPressed()
    }

    // The bundled controls need JS to call KubaNative. CSP and the client restrict resources to APK assets.
    @android.annotation.SuppressLint("SetJavaScriptEnabled")
    private fun enableLocalControls(view: WebView) {
        view.settings.javaScriptEnabled = true
    }

    private fun showControls() {
        web = WebView(this)
        web.setBackgroundColor(0xFF100E0C.toInt())
        web.settings.apply {
            allowFileAccess = false
            allowContentAccess = false
            blockNetworkLoads = true
        }
        enableLocalControls(web)
        web.addJavascriptInterface(Bridge(), "KubaNative")
        web.webViewClient = object : WebViewClient() {
            override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest) = true

            override fun shouldInterceptRequest(view: WebView, request: WebResourceRequest): WebResourceResponse? {
                val url = request.url.toString().substringBefore('?')
                if (LocalAssets.permits(url)) return null
                return WebResourceResponse("text/plain", "UTF-8", 403, "Forbidden", emptyMap(), null)
            }

            override fun onPageFinished(view: WebView, url: String) {
                if (url != PAGE || disposed) return
                pageReady = true
                if (foreground) mediaCard.start()
                updateConnection()
                evaluate("kubaRemember", cacheEnabled.toString())
                showEqualizer()
                showPanelOptions()
                connectIfAsked()
            }
        }
        val content = FrameLayout(this)
        content.setBackgroundColor(0xFF100E0C.toInt())
        content.addView(web, FrameLayout.LayoutParams(-1, -1))
        if (Build.VERSION.SDK_INT >= 35) {
            content.setOnApplyWindowInsetsListener { view, insets ->
                val area = insets.getInsets(WindowInsets.Type.systemBars() or WindowInsets.Type.displayCutout())
                view.setPadding(area.left, area.top, area.right, area.bottom)
                insets
            }
        }
        setContentView(content)
        content.requestApplyInsets()
        web.loadUrl(PAGE)
    }

    private fun evaluate(function: String, json: String) {
        if (pageReady && !disposed) web.evaluateJavascript("window.$function($json)", null)
    }

    private fun showEqualizer() {
        val curve = SavedProfiles.curve(this)?.let(MusicEq::json)
        evaluate("kubaEq", JSONObject().put("state", ProfileService.eqState(this).name.lowercase())
            .put("curve", curve).toString())
    }

    private fun resumeEqualizer() {
        ProfileService.listener = { showEqualizer() }
        DeviceLink.listener = { showExternalMode() }
        ProfileService.sync(this)
        showEqualizer()
        showPanelOptions()
    }

    /** The tile or an automatic profile may have changed the mode while this screen was away. */
    private fun showExternalMode() {
        if (target == null || busy) return
        val mode = DeviceLink.lastMode ?: confirmedMode
        val gains = DeviceLink.lastGains ?: gainBits
        if (mode == confirmedMode && gains.contentEquals(gainBits)) return
        confirmedMode = mode
        gainBits = gains
        publish()
    }

    private fun stopTone() {
        tone.stop()
        ProfileService.paused = false
    }

    private fun gainPair(values: JSONObject, name: String): DoubleArray? {
        if (values.isNull(name)) return null
        val sides = values.optJSONArray(name) ?: return values.getDouble(name).let { doubleArrayOf(it, it) }
        if (sides.length() != 2) throw JSONException(name)
        return DoubleArray(2) { sides.getDouble(it) }
    }

    /** Applies mode, gains and EQ together and pins them for the next connections. */
    private fun useProfile(json: JSONObject) {
        val profile = SavedProfiles.parse(json) ?: throw JSONException("profile")
        prefs.edit().putBoolean("remember", true).apply()
        evaluate("kubaRemember", "true")
        ProfileService.setCurve(this, profile.curve)
        runAnc("PERFIL") {
            gains(session.setSides(profile.anc, profile.trans), clearDraft = true)
            profile.mode?.let { mode(it) }
            getString(R.string.profile_pinned)
        }
    }

    private fun addTile() {
        if (Build.VERSION.SDK_INT < 33) return publish(getString(R.string.tile_manual))
        getSystemService(StatusBarManager::class.java).requestAddTileService(
            ComponentName(this, ModeTile::class.java), getString(R.string.tile_name),
            Icon.createWithResource(this, R.drawable.ic_kuba_notification), mainExecutor
        ) { result ->
            // Android stops asking after the button was added or refused, so say where it is.
            if (result == StatusBarManager.TILE_ADD_REQUEST_RESULT_TILE_NOT_ADDED) publish(getString(R.string.tile_manual))
            else publish(getString(R.string.tile_ready))
        }
    }

    private fun showPanelOptions() {
        evaluate("kubaPanel", JSONObject().put("show", SavedProfiles.panel(this))
            .put("hideIcon", SavedProfiles.hideIcon(this)).put("access", AutoProfile.hasAccess(this)).toString())
    }

    private fun setPanelOptions(value: JSONObject) {
        prefs.edit().putBoolean("panel", value.getBoolean("show"))
            .putBoolean("panelHideIcon", value.getBoolean("hideIcon")).apply()
        ProfileService.sync(this)
    }

    private fun openMediaAccess() {
        try {
            startActivity(Intent(Settings.ACTION_NOTIFICATION_LISTENER_SETTINGS))
        } catch (missing: ActivityNotFoundException) {
            publish(getString(R.string.unavailable))
        }
    }

    private fun setLandscape(on: Boolean) {
        landscape = on
        requestedOrientation = if (on) ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE
        else ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED
    }

    @Deprecated("Deprecated in Java")
    override fun onBackPressed() {
        if (landscape) evaluate("kubaBack", "") else @Suppress("DEPRECATION") super.onBackPressed()
    }

    private fun phoneReport(): List<Diagnostics.Line> {
        fun line(ok: Boolean, name: String, note: String) =
            Diagnostics.Line(if (ok) Diagnostics.Result.OK else Diagnostics.Result.FAILED, name, note)
        val battery = target?.let { batteryLevels[it] ?: DeviceLink.battery(it) }
        val microphone = checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED
        val state = ProfileService.eqState(this)
        return listOf(
            Diagnostics.Line(Diagnostics.Result.INFO, "App", packageManager.getPackageInfo(packageName, 0).versionName.orEmpty()),
            Diagnostics.Line(Diagnostics.Result.INFO, "Phone", "${Build.MANUFACTURER} ${Build.MODEL}, Android ${Build.VERSION.RELEASE}"),
            line(battery != null, "Battery", battery?.let { "$it%" } ?: "not reported by Android"),
            line(state !in listOf(ProfileService.Eq.OLD, ProfileService.Eq.UNSUPPORTED), "Music EQ", state.name),
            Diagnostics.Line(Diagnostics.Result.INFO, "Microphone permission", microphone.toString()),
            Diagnostics.Line(Diagnostics.Result.INFO, "Playing app access", AutoProfile.hasAccess(this).toString())
        )
    }

    /** Nothing leaves the phone here. The user can review the text and send it on GitHub. */
    private fun fullDiagnosis() {
        val phone = phoneReport()
        val mode = confirmedMode
        runAnc("DIAGNOSTICO_COMPLETO", timeout = 60_000L) {
            val lines = phone + Diagnostics.earbuds(session, mode)
            val report = JSONObject().put("text", Diagnostics.text(lines))
                .put("odd", lines.count { it.result == Diagnostics.Result.DIFFERENT })
                .put("failed", lines.count { it.result == Diagnostics.Result.FAILED })
            main.post { if (current) evaluate("kubaReport", report.toString()) }
            getString(R.string.report_done)
        }
    }

    /** Opens a filled-in issue in the browser. The user reviews it there and decides whether to submit. */
    private fun openIssue(value: JSONObject) {
        var body = value.getString("body")
        while (Uri.encode(body).length > ISSUE_LIMIT) body = body.dropLast(100)
        val link = Uri.parse("https://github.com/soldieg/Kuba-audio/issues/new").buildUpon()
            .appendQueryParameter("title", value.getString("title").take(120))
            .appendQueryParameter("body", body).build()
        try {
            startActivity(Intent(Intent.ACTION_VIEW, link))
        } catch (missing: ActivityNotFoundException) {
            publish(getString(R.string.unavailable))
        }
    }

    private inner class Bridge {
        @JavascriptInterface
        fun studio(): String = prefs.getString("studio-v1", null).orEmpty()

        @JavascriptInterface
        fun saveStudio(data: String): Boolean =
            data.length <= 65536 && prefs.edit().putString("studio-v1",data).commit()

        /** Apps of the launcher as [{name, app}], for the automatic profiles. */
        @JavascriptInterface
        fun apps(): String {
            val launcher = Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER)
            val found = packageManager.queryIntentActivities(launcher, 0)
                .map { it.loadLabel(packageManager).toString() to it.activityInfo.packageName }
                .filter { it.second != packageName }.distinctBy { it.second }.sortedBy { it.first.lowercase() }
            return JSONArray(found.map { JSONObject().put("name", it.first).put("app", it.second) }).toString()
        }

        @JavascriptInterface
        fun language(): String = resources.configuration.locales[0].toLanguageTag()

        @JavascriptInterface
        fun send(payload: String?) {
            if (payload == null || payload.length > 16384) return
            main.post {
                if (disposed || !foreground || !pageReady) return@post
                try {
                    handle(JSONObject(payload))
                } catch (error: JSONException) {
                    publish(getString(R.string.invalid_data))
                }
            }
        }
    }

    private fun hasConnectPermission() = Build.VERSION.SDK_INT < 31 ||
        checkSelfPermission(Manifest.permission.BLUETOOTH_CONNECT) == PackageManager.PERMISSION_GRANTED

    private fun ensureConnectPermission() {
        if (!hasConnectPermission()) {
            requestPermissions(arrayOf(Manifest.permission.BLUETOOTH_CONNECT), REQUEST_CONNECT)
        } else {
            updateConnection()
            requestNoticePermission()
        }
    }

    private fun requestNoticePermission() {
        if (Build.VERSION.SDK_INT < 33 ||
            checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) == PackageManager.PERMISSION_GRANTED) return
        val notice = getSharedPreferences("connection_notice", MODE_PRIVATE)
        if (notice.getBoolean("permission_requested", false)) return
        notice.edit().putBoolean("permission_requested", true).apply()
        requestPermissions(arrayOf(Manifest.permission.POST_NOTIFICATIONS), REQUEST_CONNECTION_NOTICE)
    }

    override fun onRequestPermissionsResult(code: Int, permissions: Array<out String>, results: IntArray) {
        super.onRequestPermissionsResult(code, permissions, results)
        if (code == micRequest) {
            if (foreground && !disposed) {
                if (results.firstOrNull() == PackageManager.PERMISSION_GRANTED) startInput()
                else evaluate("kubaMic", JSONObject().put("state","denied").toString())
            }
            return
        }
        if (code != REQUEST_CONNECT) return
        if (results.firstOrNull() == PackageManager.PERMISSION_GRANTED) {
            updateConnection()
            requestNoticePermission()
        } else record("PERMISSAO", "NEGADA", getString(R.string.permission_needed))
    }

    private fun bluetoothEnabled() = try {
        adapter?.isEnabled == true
    } catch (denied: SecurityException) {
        false
    }

    private fun scheduleBatteryRefresh() {
        main.removeCallbacks(refreshBattery)
        if (foreground && target != null) main.postDelayed(refreshBattery, BATTERY_REFRESH_MS)
    }

    private fun connectedDevice(): BluetoothDevice? {
        if (!hasConnectPermission() || !bluetoothEnabled()) return null
        return try {
            if (!profileRequested) {
                profileRequested = adapter?.getProfileProxy(this, profileListener, BluetoothProfile.A2DP) == true
            }
            // The profile proxy takes a moment to answer. The audio route is already known.
            val devices = a2dp?.connectedDevices?.filter(::isMali2) ?: listOfNotNull(DeviceLink.device(this))
            devices.firstOrNull { it == target } ?: devices.firstOrNull()
        } catch (denied: SecurityException) {
            null
        }
    }

    private fun updateConnection() {
        if (!foreground || !pageReady || disposed) return
        changeDevice(connectedDevice())
        publish()
    }

    private fun changeDevice(next: BluetoothDevice?) {
        if (target == next) return
        main.removeCallbacks(retrySync)
        target?.let { batteryLevels.remove(it) }
        operation = null
        // On start the channel may already be open and the mode already known.
        if (target != null || next == null) {
            DeviceLink.drop()
            DeviceLink.forget()
        }
        if (mic.adaptive) mic.clear()
        target = next
        evaluate("kubaFilters", "null")
        confirmedMode = if (next == null) null else DeviceLink.lastMode
        gainBits = null
        syncAttempts = 0
        evaluate("kubaDeviceDetails", JSONObject.quote(""))
        publish(clearDraft = true)
        scheduleBatteryRefresh()
        syncConnectedDevice()
    }

    private fun disconnectPressed() {
        val device = target ?: return
        mic.clear()
        operation = null
        DeviceLink.setAudio(this, device, false) { asked ->
            if (asked || !foreground) return@setAudio
            publish(getString(R.string.disconnect_manual))
            startActivity(Intent(Settings.ACTION_BLUETOOTH_SETTINGS))
        }
    }

    private fun connectPressed() {
        updateConnection()
        when {
            !hasConnectPermission() -> ensureConnectPermission()
            target == null -> {
                val paired = DeviceLink.paired(this).singleOrNull()
                if (paired == null) startActivity(Intent(Settings.ACTION_BLUETOOTH_SETTINGS))
                else DeviceLink.setAudio(this, paired, true) { asked ->
                    if (asked || !foreground) return@setAudio
                    startActivity(Intent(Settings.ACTION_BLUETOOTH_SETTINGS))
                }
            }
            !busy -> {
                main.removeCallbacks(retrySync)
                syncAttempts = 0
                syncConnectedDevice()
            }
        }
    }

    private fun fiveDecimals(value: Double) = kotlin.math.round(value * 100_000) / 100_000

    private fun pairDb(offset: Int): Double? {
        val bits = gainBits ?: return null
        val left = AncIdentity.db(Float.fromBits(bits[offset]))
        val right = AncIdentity.db(Float.fromBits(bits[offset + 1]))
        return left.takeIf { it.isFinite() && abs(it - right) < 0.00002 }?.let(::fiveDecimals)
    }

    private fun publish(message: String? = null, clearDraft: Boolean = false) {
        if (!pageReady || disposed) return
        val gains = JSONObject().put("anc", pairDb(0) ?: JSONObject.NULL)
            .put("trans", pairDb(2) ?: JSONObject.NULL)
        fun sides(offset: Int) = gainBits?.let { bits ->
            JSONArray(List(2) { fiveDecimals(AncIdentity.db(Float.fromBits(bits[offset + it]))) })
        } ?: JSONObject.NULL
        val state = JSONObject()
            .put("sides", JSONObject().put("anc", sides(0)).put("trans", sides(2)))
            .put("connected", target != null)
            .put("battery", target?.let { batteryLevels[it] ?: DeviceLink.battery(it) } ?: JSONObject.NULL)
            .put("bluetoothEnabled", bluetoothEnabled())
            .put("controlsReady", gainBits != null)
            .put("busy", busy)
            .put("mode", confirmedMode?.name?.lowercase() ?: JSONObject.NULL)
            .put("gains", gains)
        if (message != null) state.put("message", message)
        if (clearDraft) state.put("clearDraft", true)
        evaluate("kubaUpdate", state.toString())
    }

    private fun saveDeviceCache(gains: IntArray? = gainBits) {
        val address = target?.address ?: return
        if (!cacheEnabled) return
        val editor = prefs.edit()
        if (address != prefs.getString("deviceCache", null)) {
            editor.remove("gainCache").remove("modeCache").putString("deviceCache", address)
        }
        gains?.let { editor.putString("gainCache", JSONArray(it.toList()).toString()) }
        confirmedMode?.let { editor.putString("modeCache", it.name) }
        editor.apply()
    }

    // Only the running operation may publish a result, including after reconnecting the same device.
    private inner class Operation {
        lateinit var session: AncIdentity.Session
        val current get() = !disposed && operation === this

        fun gains(values: IntArray, clearDraft: Boolean = false, save: Boolean = true) {
            main.post {
                if (!current) return@post
                gainBits = values
                DeviceLink.confirm(this@MainActivity, null, values)
                if (save) saveDeviceCache()
                publish(clearDraft = clearDraft)
            }
        }

        fun mode(value: AncIdentity.Mode) {
            session.setMode(value)
            main.post {
                if (!current) return@post
                confirmedMode = value
                // The gains on the earbuds may be temporary, from a test or an automatic profile.
                saveDeviceCache(gains = null)
                DeviceLink.confirm(this@MainActivity, value)
            }
        }
    }

    private fun runAnc(
        origin: String,
        completed: ((String) -> Unit)? = null,
        timeout: Long = 15_000L,
        action: Operation.() -> String
    ) {
        val device = target ?: return
        if (disposed || !foreground) return
        if (busy) {
            record(origin, "OCUPADO", getString(R.string.busy))
            return
        }
        if (!hasConnectPermission()) {
            record(origin, "PERMISSAO", getString(R.string.permission_needed))
            return
        }
        if (!isMali2(device)) {
            record(origin, "ALVO_INCOMPATIVEL", getString(R.string.select_device))
            completed?.invoke(getString(R.string.unknown_device))
            return
        }
        val running = Operation()
        operation = running
        record(origin, "CONSULTANDO", getString(R.string.query))
        DeviceLink.run(device, { session ->
            running.session = session
            running.action()
        }, timeout) { result ->
            if (!running.current) return@run
            operation = null
            val error = result.exceptionOrNull()
            val text = when (error) {
                null -> result.getOrThrow()
                is SecurityException -> getString(R.string.permission_needed)
                is SocketTimeoutException -> getString(R.string.timeout_write)
                else -> getString(R.string.failed_read, DeviceMessages.describe(this, error))
            }
            record(origin, if (error == null) "RESPOSTA_VALIDADA" else "FALHA", text)
            completed?.invoke(text)
            updateConnection()
        }
    }

    private fun syncConnectedDevice() {
        val device = target ?: return
        if (!foreground || busy) return
        main.removeCallbacks(retrySync)
        syncAttempts++
        runAnc("SINCRONIZACAO", completed = {
            if (device == target && gainBits == null && foreground && syncAttempts < 3) {
                main.postDelayed(retrySync, 600L * syncAttempts)
            }
        }) {
            gains(session.readProfileGains(), save = false)
            if (!cacheEnabled || device.address != prefs.getString("deviceCache", null)) {
                return@runAnc getString(R.string.gains_read)
            }
            val storedGains = prefs.getString("gainCache", null)
            val storedMode = prefs.getString("modeCache", null)
            if (storedGains != null) {
                val values = try {
                    val array = JSONArray(storedGains)
                    if (array.length() != 4) throw JSONException(getString(R.string.gains_incomplete))
                    IntArray(4) { array.getInt(it) }
                } catch (error: JSONException) {
                    throw IOException(getString(R.string.invalid_gains), error)
                }
                session.applyProfileGains(values)
                gains(session.readProfileGains())
            }
            if (storedMode != null) {
                val saved = AncIdentity.Mode.entries.firstOrNull { it.name == storedMode }
                    ?: throw IOException(getString(R.string.invalid_mode))
                mode(saved)
            }
            getString(if (storedGains != null || storedMode != null) R.string.restored else R.string.gains_read)
        }
    }

    private fun modeName(mode: AncIdentity.Mode?) = getString(when (mode) {
        null -> R.string.unavailable
        AncIdentity.Mode.NORMAL -> R.string.mode_normal
        AncIdentity.Mode.ANC -> R.string.mode_anc
        AncIdentity.Mode.TRANSPARENCIA -> R.string.mode_trans
    })

    private fun AncIdentity.Session.gainReport() =
        readGains(resources.getStringArray(R.array.gain_names), getString(R.string.linear))

    private fun handle(request: JSONObject) {
        if (mic.adaptive && request.getString("action") !in listOf("mic-clear","mic-auto","mic-record")) mic.clear()
        when (request.getString("action")) {
            "read-filters" -> runAnc("ANC_FILTROS") {
                val response = JSONArray(session.readFilters()).toString()
                main.post {
                    if (current) evaluate("kubaFilters", response)
                }
                getString(R.string.filters_loaded)
            }
            "mic-record", "mic-auto" -> {
                levelRequest = false
                ambientRequest = request.getString("action") == "mic-auto"
                if (checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED) startInput()
                else requestPermissions(arrayOf(Manifest.permission.RECORD_AUDIO),micRequest)
            }
            "eq-apply" -> {
                val curve = MusicEq.parse(request.getJSONObject("value")) ?: throw JSONException("equalizer")
                ProfileService.setCurve(this, curve)
            }
            "eq-off" -> ProfileService.setCurve(this, null)
            "profile" -> useProfile(request.getJSONObject("value"))
            "auto" -> ProfileService.sync(this)
            "add-tile" -> addTile()
            "add-widget" -> if (!PanelWidget.offer(this)) publish(getString(R.string.widget_manual))
            "panel" -> setPanelOptions(request.getJSONObject("value"))
            "media-access" -> openMediaAccess()
            "landscape" -> setLandscape(request.getBoolean("value"))
            "disconnect" -> disconnectPressed()
            "diagnose" -> fullDiagnosis()
            "issue" -> openIssue(request.getJSONObject("value"))
            "mic-level" -> {
                levelRequest = true
                if (checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED) startInput()
                else requestPermissions(arrayOf(Manifest.permission.RECORD_AUDIO), micRequest)
            }
            "tone" -> {
                val value = request.getJSONObject("value")
                ProfileService.paused = true
                try {
                    tone.play(value.getDouble("hz"), value.getInt("ear").coerceIn(0, 1), value.getDouble("db"))
                } catch (error: RuntimeException) {
                    stopTone()
                    publish(getString(R.string.tone_failed))
                }
            }
            "tone-stop" -> stopTone()
            "mic-play" -> mic.listen()
            "mic-clear" -> mic.clear()
            "connect" -> connectPressed()
            "mode" -> {
                val value = request.getString("value")
                val selected = AncIdentity.Mode.entries.firstOrNull { it.name.lowercase() == value } ?: return
                runAnc("ANC_MODO") {
                    mode(selected)
                    getString(R.string.mode_ok, modeName(selected))
                }
            }
            "apply" -> {
                val values = request.getJSONObject("value")
                val anc = gainPair(values, "anc")
                val trans = gainPair(values, "trans")
                if (anc == null && trans == null) return
                runAnc("ANC_GANHOS") {
                    gains(session.setSides(anc, trans), clearDraft = true, save = !values.optBoolean("temp"))
                    getString(R.string.applied)
                }
            }
            "reset" -> confirmRestore(false)
            "restore" -> confirmRestore(true)
            "ganhos" -> runAnc("ANC_GANHOS") {
                gains(session.readProfileGains())
                session.gainReport()
            }
            "info" -> checkDevice(false)
            "exportar-anc" -> confirmDiagnostic()
            "cache-settings" -> {
                val enabled = request.getBoolean("value")
                val editor = prefs.edit().putBoolean("remember", enabled)
                if (!enabled) editor.remove("deviceCache").remove("gainCache").remove("modeCache")
                editor.apply()
                if (enabled) saveDeviceCache()
            }
            "auri" -> startActivity(Intent(Intent.ACTION_VIEW, Uri.parse("https://equalizador.kuba.audio/")))
            "volume-set" -> if (!mediaCard.setVolume(request.getInt("value"))) publish(getString(R.string.volume_failed))
            "prev" -> mediaKey(KeyEvent.KEYCODE_MEDIA_PREVIOUS, R.string.previous_track)
            "toggle" -> mediaKey(KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE, R.string.toggle)
            "next" -> mediaKey(KeyEvent.KEYCODE_MEDIA_NEXT, R.string.next_track)
            "volume-down" -> adjustMediaVolume(AudioManager.ADJUST_LOWER)
            "volume-up" -> adjustMediaVolume(AudioManager.ADJUST_RAISE)
        }
    }

    private fun confirmRestore(all: Boolean) {
        val device = target ?: return
        if (busy) return
        AlertDialog.Builder(this)
            .setTitle(if (all) R.string.restore_all else R.string.restore_gains)
            .setMessage(if (all) R.string.confirm_all else R.string.confirm_gains)
            .setNegativeButton(R.string.cancel, null)
            .setPositiveButton(R.string.restore) { _, _ ->
                if (device != target) return@setPositiveButton
                runAnc("ANC_RESTAURAR") {
                    session.restoreGains()
                    main.post {
                        if (current) evaluate("resetFilterDraft","")
                    }
                    gains(session.readProfileGains(), clearDraft = true)
                    if (all) {
                        try {
                            mode(AncIdentity.Mode.NORMAL)
                        } catch (error: IOException) {
                            return@runAnc getString(R.string.failed_mode, DeviceMessages.describe(this@MainActivity, error))
                        }
                    }
                    getString(if (all) R.string.restored_mode else R.string.restored_gains)
                }
            }.show()
    }

    private fun confirmDiagnostic() {
        val device = target ?: return
        if (busy || pendingReport != null) return
        AlertDialog.Builder(this)
            .setTitle(R.string.diagnosis)
            .setMessage(R.string.diagnosis_message)
            .setNegativeButton(R.string.no, null)
            .setPositiveButton(R.string.yes) { _, _ -> if (device == target) checkDevice(true) }
            .show()
    }

    private fun checkDevice(export: Boolean) {
        val device = target ?: return
        if (busy || (export && pendingReport != null)) return
        val name = bluetoothName(device) ?: "Kuba Mali 2"
        val summary = getString(R.string.summary, name, modeName(confirmedMode))
        evaluate("kubaDeviceDetails", JSONObject.quote(summary + "\n" + getString(R.string.checking)))
        runAnc(if (export) "DIAGNOSTICO" else "DADOS_FONE", completed = { result ->
            val details = summary + "\n" + result
            evaluate("kubaDeviceDetails", JSONObject.quote(details))
            if (export) saveReport(name, details)
        }) {
            val identity = session.identity
            val family = identity.family ?: getString(R.string.unknown_chip)
            getString(R.string.identity, identity.protocol, family) + "\n" + session.gainReport()
        }
    }

    private fun mediaKey(code: Int, label: Int) {
        mediaAction(label) { manager ->
            manager.dispatchMediaKeyEvent(KeyEvent(KeyEvent.ACTION_DOWN, code))
            manager.dispatchMediaKeyEvent(KeyEvent(KeyEvent.ACTION_UP, code))
            main.postDelayed({ mediaCard.update() }, 450L)
        }
    }

    private fun adjustMediaVolume(direction: Int) {
        val label = if (direction == AudioManager.ADJUST_RAISE) R.string.volume_up else R.string.volume_down
        mediaAction(label) { manager ->
            manager.adjustStreamVolume(AudioManager.STREAM_MUSIC, direction, AudioManager.FLAG_SHOW_UI)
            mediaCard.update()
        }
    }

    private fun mediaAction(label: Int, action: (AudioManager) -> Unit) {
        val manager = audio ?: return
        val name = getString(label)
        try {
            val before = audioSnapshot(manager)
            action(manager)
            record("ANDROID_MIDIA", "ENVIADO", getString(R.string.media_before, name, before))
            main.postDelayed({
                if (!disposed) record("ANDROID_MIDIA", "ESTADO_OBSERVADO",
                    getString(R.string.media_after, name, audioSnapshot(manager)))
            }, 600L)
        } catch (error: RuntimeException) {
            record("ANDROID_MIDIA", "ERRO", name + " · " + DeviceMessages.describe(this, error))
        }
    }

    private fun audioSnapshot(manager: AudioManager): String = try {
        val current = manager.getStreamVolume(AudioManager.STREAM_MUSIC)
        val max = manager.getStreamMaxVolume(AudioManager.STREAM_MUSIC)
        val playback = getString(if (manager.isMusicActive) R.string.playing else R.string.idle)
        val fixed = if (manager.isVolumeFixed) " · " + getString(R.string.volume_fixed) else ""
        getString(R.string.media_status, current, max, playback) + fixed
    } catch (error: RuntimeException) {
        getString(R.string.unavailable)
    }

    private fun record(source: String, state: String, note: String) {
        val event = JSONObject()
            .put("timestampUtc", Instant.now().toString())
            .put("elapsedRealtimeMs", SystemClock.elapsedRealtime())
            .put("origin", source).put("status", state).put("detail", note)
        events.addLast(event)
        if (events.size > EVENT_LIMIT) events.removeFirst()
        publish(note)
    }

    private fun saveReport(name: String, details: String) {
        if (!foreground || disposed) return
        try {
            pendingReport = JSONObject()
                .put("appVersion", packageManager.getPackageInfo(packageName, 0).versionName)
                .put("platform", "Android")
                .put("device", name)
                .put("checkedAtUtc", Instant.now().toString())
                .put("details", details)
                .toString(2)
            val intent = Intent(Intent.ACTION_CREATE_DOCUMENT)
                .setType("application/json")
                .addCategory(Intent.CATEGORY_OPENABLE)
                .putExtra(Intent.EXTRA_TITLE, "kuba_mali2_diagnostico.json")
            startActivityForResult(intent, REQUEST_SAVE)
        } catch (error: Exception) {
            pendingReport = null
            publish(getString(R.string.failed_prepare, DeviceMessages.describe(this, error)))
        }
    }

    override fun onSaveInstanceState(state: Bundle) {
        state.putString("pendingReport", pendingReport)
        super.onSaveInstanceState(state)
    }

    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        super.onActivityResult(requestCode, resultCode, data)
        if (requestCode != REQUEST_SAVE) return
        val report = pendingReport
        pendingReport = null
        if (resultCode != RESULT_OK || report == null) return
        val destination = data?.data ?: return
        try {
            val stream = contentResolver.openOutputStream(destination, "wt")
                ?: throw IOException(getString(R.string.destination_error))
            stream.use { it.write(report.toByteArray(Charsets.UTF_8)) }
            publish(getString(R.string.exported))
        } catch (error: Exception) {
            if (error !is IOException && error !is SecurityException) throw error
            publish(getString(R.string.failed_export, DeviceMessages.describe(this, error)))
        }
    }

    override fun onStart() {
        super.onStart()
        foreground = true
        visible = true
        resumeEqualizer()
        if (pageReady) {
            mediaCard.start()
            updateConnection()
            if (gainBits == null && syncAttempts < 3) syncConnectedDevice()
        }
    }

    override fun onResume() {
        super.onResume()
        updateConnection()
        scheduleBatteryRefresh()
        connectIfAsked()
    }

    override fun onStop() {
        foreground = false
        visible = false
        stopTone()
        ProfileService.listener = null
        DeviceLink.listener = null
        mic.clear()
        main.removeCallbacks(refreshBattery)
        main.removeCallbacks(retrySync)
        mediaCard.stop()
        super.onStop()
    }

    override fun onDestroy() {
        disposed = true
        mic.close()
        mediaCard.stop()
        main.removeCallbacksAndMessages(null)
        unregisterReceiver(bluetoothReceiver)
        a2dp?.let { adapter?.closeProfileProxy(BluetoothProfile.A2DP, it) }
        web.removeJavascriptInterface("KubaNative")
        (web.parent as? ViewGroup)?.removeView(web)
        web.destroy()
        operation = null
        super.onDestroy()
    }
}
