package com.mali2.inspector;

import android.Manifest;
import android.app.Activity;
import android.app.AlertDialog;
import android.bluetooth.BluetoothA2dp;
import android.bluetooth.BluetoothAdapter;
import android.bluetooth.BluetoothDevice;
import android.bluetooth.BluetoothManager;
import android.bluetooth.BluetoothProfile;
import android.bluetooth.BluetoothSocket;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.content.pm.PackageManager;
import android.media.AudioManager;
import android.os.Build;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.view.KeyEvent;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.io.IOException;
import java.io.OutputStream;
import java.nio.charset.StandardCharsets;
import java.text.SimpleDateFormat;
import java.util.ArrayList;
import java.util.Date;
import java.util.Locale;
import java.util.UUID;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

/** Android controls and local diagnostics for Kuba Mali 2. */
public final class MainActivity extends Activity {
    private static final UUID SPP_UUID = UUID.fromString("00001101-0000-1000-8000-00805F9B34FB");
    private static final int REQUEST_CONNECT = 71;
    private static final int REQUEST_CONNECTION_NOTICE = 72;
    private static final int REQUEST_SAVE = 73;
    private static final int EVENT_LIMIT = 420;
    private final ExecutorService io = Executors.newSingleThreadExecutor();
    private final Handler main = new Handler(Looper.getMainLooper());
    private final ArrayList<JSONObject> events = new ArrayList<>();
    private BluetoothSocket identitySocket;
    private final java.util.concurrent.ConcurrentHashMap<String, AncIdentity.Mode> confirmedModes =
        new java.util.concurrent.ConcurrentHashMap<>();
    private boolean foreground;
    private AudioManager audio;
    private MediaCard mediaCard;
    private String pendingReport;
    private volatile boolean destroyed;

    private static final String V4_PAGE = "file:///android_asset/cuba_v4/index.html";
    private android.webkit.WebView v4;
    private boolean v4Ready;
    private BluetoothDevice v4Target;
    private static final String ACTION_BATTERY_LEVEL = "android.bluetooth.device.action.BATTERY_LEVEL_CHANGED";
    private static final String EXTRA_BATTERY_LEVEL = "android.bluetooth.device.extra.BATTERY_LEVEL";
    private static final long BATTERY_REFRESH_MS = 60_000;
    private BluetoothProfile a2dp;
    private boolean profileRequested;
    private boolean bluetoothReceiverRegistered;
    private boolean v4ControlsReady;
    private int syncAttempts;
    private boolean v4ClearDraft;
    private int[] v4GainBits;
    private final java.util.HashMap<BluetoothDevice, Integer> batteryLevels = new java.util.HashMap<>();
    private final Runnable refreshBattery = () -> {
        updateV4Connection();
        scheduleBatteryRefresh();
    };
    private final Runnable retrySync = this::syncConnectedDevice;

    private final BluetoothProfile.ServiceListener profileListener = new BluetoothProfile.ServiceListener() {
        @Override public void onServiceConnected(int profile, BluetoothProfile proxy) {
            if (destroyed) {
                BluetoothAdapter bluetooth = adapter();
                if (bluetooth != null) bluetooth.closeProfileProxy(profile, proxy);
                return;
            }
            a2dp = proxy;
            updateV4Connection();
        }

        @Override public void onServiceDisconnected(int profile) {
            a2dp = null;
            updateV4Connection();
        }
    };

    private final BroadcastReceiver bluetoothReceiver = new BroadcastReceiver() {
        @Override public void onReceive(Context context, Intent intent) {
            String action = intent.getAction();
            if (BluetoothAdapter.ACTION_STATE_CHANGED.equals(action)) {
                if (!bluetoothEnabled()) batteryLevels.clear();
                updateV4Connection();
                return;
            }
            BluetoothDevice device = Build.VERSION.SDK_INT >= 33
                ? intent.getParcelableExtra(BluetoothDevice.EXTRA_DEVICE, BluetoothDevice.class)
                : intent.getParcelableExtra(BluetoothDevice.EXTRA_DEVICE);
            if (device == null || !isMali2(device)) return;
            if (ACTION_BATTERY_LEVEL.equals(action)) {
                int level = intent.getIntExtra(EXTRA_BATTERY_LEVEL, -1);
                if (level >= 0 && level <= 100) batteryLevels.put(device, level);
                else batteryLevels.remove(device);
                if (foreground && device.equals(v4Target)) publishV4(null);
                return;
            }
            int state = intent.getIntExtra(BluetoothProfile.EXTRA_STATE, -1);
            if (state == BluetoothProfile.STATE_DISCONNECTED) batteryLevels.remove(device);
            updateV4Connection();
        }
    };

    private void showV4() {
        if (v4 == null) {
            v4 = new android.webkit.WebView(this);
            v4.setBackgroundColor(0xFF100E0C);
            android.webkit.WebSettings settings = v4.getSettings();
            settings.setJavaScriptEnabled(true);
            settings.setAllowFileAccess(false);
            settings.setAllowContentAccess(false);
            settings.setBlockNetworkLoads(true);
            v4.addJavascriptInterface(new V4Bridge(), "KubaNative");
            v4.setWebViewClient(new android.webkit.WebViewClient() {
                @Override public boolean shouldOverrideUrlLoading(android.webkit.WebView view,
                    android.webkit.WebResourceRequest request) { return true; }

                @Override public void onPageFinished(android.webkit.WebView view, String url) {
                    if (V4_PAGE.equals(url)) {
                        v4Ready = true;
                        if (foreground) mediaCard.start();
                        updateV4Connection();
                        v4.evaluateJavascript("window.kubaRemember(" + cacheEnabled() + ")", null);
                    }
                }
            });
            v4.loadUrl(V4_PAGE);
        }
        android.widget.FrameLayout content = new android.widget.FrameLayout(this);
        content.setBackgroundColor(0xFF100E0C);
        content.addView(v4, new android.widget.FrameLayout.LayoutParams(-1, -1));
        if (Build.VERSION.SDK_INT >= 35) {
            content.setOnApplyWindowInsetsListener((view, insets) -> {
                android.graphics.Insets safeArea = insets.getInsets(
                    android.view.WindowInsets.Type.systemBars() | android.view.WindowInsets.Type.displayCutout());
                view.setPadding(safeArea.left, safeArea.top, safeArea.right, safeArea.bottom);
                return insets;
            });
        }
        setContentView(content);
        content.requestApplyInsets();
    }

    @Override protected void onResume() {
        super.onResume();
        updateV4Connection();
        scheduleBatteryRefresh();
    }

    private boolean bluetoothEnabled() {
        BluetoothAdapter bluetooth = adapter();
        return bluetooth != null && bluetooth.isEnabled();
    }

    private void watchBluetooth() {
        if (!bluetoothReceiverRegistered) {
            IntentFilter filter = new IntentFilter(BluetoothAdapter.ACTION_STATE_CHANGED);
            filter.addAction(BluetoothA2dp.ACTION_CONNECTION_STATE_CHANGED);
            filter.addAction(ACTION_BATTERY_LEVEL);
            if (Build.VERSION.SDK_INT >= 33) {
                registerReceiver(bluetoothReceiver, filter, Context.RECEIVER_EXPORTED);
            } else {
                registerReceiver(bluetoothReceiver, filter);
            }
            bluetoothReceiverRegistered = true;
        }
    }

    private void scheduleBatteryRefresh() {
        main.removeCallbacks(refreshBattery);
        if (foreground && v4Target != null) main.postDelayed(refreshBattery, BATTERY_REFRESH_MS);
    }

    private void updateV4Connection() {
        if (!v4Ready || !foreground || destroyed) return;
        BluetoothDevice connected = null;
        if (hasConnectPermission() && bluetoothEnabled()) {
            BluetoothAdapter bluetooth = adapter();
            try {
                if (!profileRequested) {
                    profileRequested = bluetooth.getProfileProxy(this, profileListener, BluetoothProfile.A2DP);
                }
                if (a2dp != null) {
                    for (BluetoothDevice device : a2dp.getConnectedDevices()) {
                        if (!isMali2(device)) continue;
                        if (device.equals(v4Target)) { connected = device; break; }
                        if (connected == null) connected = device;
                    }
                }
            } catch (SecurityException ignored) { }
        }
        if (!java.util.Objects.equals(v4Target, connected)) {
            main.removeCallbacks(retrySync);
            if (v4Target != null) {
                confirmedModes.remove(v4Target.getAddress());
                batteryLevels.remove(v4Target);
                closeIdentitySocket(identitySocket);
            }
            v4Target = connected;
            v4ControlsReady = false;
            v4GainBits = null;
            syncAttempts = 0;
            v4ClearDraft = true;
            showDeviceDetails("");
            scheduleBatteryRefresh();
            syncConnectedDevice();
        }
        publishV4(null);
    }

    private void onConnectPressed() {
        updateV4Connection();
        if (!hasConnectPermission()) {
            ensureConnectPermission();
        } else if (v4Target != null) {
            if (ancBusy()) return;
            main.removeCallbacks(retrySync);
            syncAttempts = 0;
            syncConnectedDevice();
        } else {
            startActivity(new Intent(android.provider.Settings.ACTION_BLUETOOTH_SETTINGS));
        }
    }

    private void syncConnectedDevice() {
        BluetoothDevice target = v4Target;
        if (!foreground || target == null || ancBusy()) return;
        syncAttempts++;
        runAncOn(target, "SINCRONIZACAO", (session, device) -> {
            pushV4Gains(device, session.readProfileGains(), false, false);
            String address = device.getAddress();
            if (!cacheEnabled() || !address.equals(eqPrefs().getString("deviceCache", null))) {
                return "Ganhos atuais lidos.";
            }
            String storedGains = eqPrefs().getString("gainCache", null);
            String storedMode = eqPrefs().getString("modeCache", null);
            if (storedGains != null) {
                try {
                    JSONArray array = new JSONArray(storedGains);
                    if (array.length() != 4) throw new JSONException("Ganhos incompletos");
                    int[] values = new int[4];
                    for (int i = 0; i < values.length; i++) values[i] = array.getInt(i);
                    session.applyProfileGains(values);
                    pushV4Gains(device, session.readProfileGains(), false);
                } catch (JSONException error) {
                    throw new IOException("Cache de ganhos inválido", error);
                }
            }
            if (storedMode != null) {
                AncIdentity.Mode mode;
                try { mode = AncIdentity.Mode.valueOf(storedMode); }
                catch (IllegalArgumentException error) { throw new IOException("Cache de modo inválido", error); }
                session.setMode(mode);
                rememberMode(device, mode);
            }
            return storedGains != null || storedMode != null
                ? "Ajustes salvos recuperados e conferidos." : "Ganhos atuais lidos.";
        }, result -> {
            if (!target.equals(v4Target) || v4ControlsReady || !foreground) return;
            if (syncAttempts < 3) main.postDelayed(retrySync, 2500L * syncAttempts);
        });
    }

    private double v4PairDb(int offset) {
        if (v4GainBits == null) return Double.NaN;
        float left = Float.intBitsToFloat(v4GainBits[offset]);
        float right = Float.intBitsToFloat(v4GainBits[offset + 1]);
        if (left <= 0 || right <= 0) return Double.NaN;
        double leftDb = 20 * Math.log10(left), rightDb = 20 * Math.log10(right);
        return Math.abs(leftDb - rightDb) < .01 ? leftDb : Double.NaN;
    }

    private void publishV4(String message) {
        if (!v4Ready || destroyed) return;
        try {
            JSONObject update = new JSONObject();
            update.put("connected", v4Target != null);
            Integer battery = v4Target == null ? null : batteryLevels.get(v4Target);
            update.put("battery", battery == null ? JSONObject.NULL : battery);
            update.put("bluetoothEnabled", bluetoothEnabled());
            update.put("controlsReady", v4ControlsReady);
            update.put("busy", ancBusy());
            AncIdentity.Mode mode = v4Target == null ? null : confirmedModes.get(v4Target.getAddress());
            update.put("mode", mode == null ? JSONObject.NULL : mode.name().toLowerCase(Locale.ROOT));
            JSONObject gains = new JSONObject();
            double anc = v4PairDb(0), trans = v4PairDb(2);
            gains.put("anc", Double.isFinite(anc) ? anc : JSONObject.NULL);
            gains.put("trans", Double.isFinite(trans) ? trans : JSONObject.NULL);
            update.put("gains", gains);
            if (message != null) update.put("message", message);
            if (v4ClearDraft) {
                update.put("clearDraft", true);
                v4ClearDraft = false;
            }
            v4.evaluateJavascript("window.kubaUpdate(" + update + ")", null);
        } catch (JSONException ignored) { }
    }

    private void pushV4Gains(BluetoothDevice target, int[] values, boolean clearDraft) {
        pushV4Gains(target, values, clearDraft, true);
    }

    private void pushV4Gains(BluetoothDevice target, int[] values, boolean clearDraft, boolean saveCache) {
        main.post(() -> {
            if (!target.equals(v4Target) || destroyed) return;
            v4GainBits = values;
            v4ControlsReady = true;
            if (saveCache && cacheEnabled()) saveDeviceCache();
            v4ClearDraft |= clearDraft;
            publishV4(null);
        });
    }

    private final class V4Bridge {
        @android.webkit.JavascriptInterface public void send(String payload) {
            if (payload == null || payload.length() > 4096) return;
            main.post(() -> {
                if (destroyed || !foreground || !v4Ready) return;
                try { handleV4(new JSONObject(payload)); }
                catch (JSONException error) { publishV4("Dados inválidos."); }
            });
        }
    }

    private android.content.SharedPreferences eqPrefs() {
        return getSharedPreferences("cuba_eq_layout", MODE_PRIVATE);
    }

    private boolean cacheEnabled() {
        return eqPrefs().getBoolean("remember", false);
    }

    private void saveDeviceCache() {
        if (v4Target == null || !cacheEnabled()) return;
        String address = v4Target.getAddress();
        android.content.SharedPreferences.Editor cache = eqPrefs().edit();
        if (!address.equals(eqPrefs().getString("deviceCache", null))) {
            cache.remove("gainCache").remove("modeCache").putString("deviceCache", address);
        }
        if (v4GainBits != null) {
            JSONArray gains = new JSONArray();
            for (int value : v4GainBits) gains.put(value);
            cache.putString("gainCache", gains.toString());
        }
        AncIdentity.Mode mode = confirmedModes.get(address);
        if (mode != null) cache.putString("modeCache", mode.name());
        cache.apply();
    }

    private void handleV4(JSONObject request) throws JSONException {
        switch (request.getString("action")) {
            case "connect":
                onConnectPressed();
                return;
            case "mode":
                if (v4Target == null) return;
                AncIdentity.Mode mode;
                switch (request.getString("value")) {
                    case "normal": mode = AncIdentity.Mode.NORMAL; break;
                    case "anc": mode = AncIdentity.Mode.ANC; break;
                    case "transparencia": mode = AncIdentity.Mode.TRANSPARENCIA; break;
                    default: return;
                }
                runAncOn(v4Target, "ANC_MODO", (session, device) -> {
                    session.setMode(mode);
                    rememberMode(device, mode);
                    return mode.label + " confirmado pelo fone.";
                });
                return;
            case "apply":
                if (v4Target == null) return;
                JSONObject gains = request.getJSONObject("value");
                Double anc = gains.has("anc") ? gains.getDouble("anc") : null;
                Double trans = gains.has("trans") ? gains.getDouble("trans") : null;
                if (anc == null && trans == null) return;
                runAncOn(v4Target, "ANC_GANHOS", (session, device) -> {
                    int[] values = session.setAbsoluteGains(anc, trans);
                    pushV4Gains(device, values, true);
                    return "Ganhos aplicados e conferidos por leitura.";
                });
                return;
            case "reset": if (v4Target != null) confirmAncRestore(false); return;
            case "restore": if (v4Target != null && !ancBusy()) confirmAncRestore(true); return;
            case "ganhos":
                if (v4Target != null) runAncOn(v4Target, "ANC_GANHOS", (session, device) -> {
                    pushV4Gains(device, session.readProfileGains(), false);
                    return session.readGains();
                });
                return;
            case "info": checkDevice(false); return;
            case "exportar-anc": confirmDiagnostic(); return;
            case "cache-settings":
                boolean enabled = request.getBoolean("value");
                android.content.SharedPreferences.Editor cache = eqPrefs().edit().putBoolean("remember", enabled);
                if (!enabled) cache.remove("deviceCache").remove("gainCache").remove("modeCache");
                cache.apply();
                if (enabled) saveDeviceCache();
                return;
            case "auri":
                startActivity(new Intent(Intent.ACTION_VIEW, android.net.Uri.parse("https://equalizador.kuba.audio/")));
                return;
            case "volume-set":
                if (!mediaCard.setVolume(request.getInt("value"))) publishV4("O Android não pôde ajustar o volume.");
                return;
            case "prev": mediaKey(android.view.KeyEvent.KEYCODE_MEDIA_PREVIOUS, "Anterior"); return;
            case "toggle": mediaKey(android.view.KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE, "Play/Pause"); return;
            case "next": mediaKey(android.view.KeyEvent.KEYCODE_MEDIA_NEXT, "Próxima"); return;
            case "volume-down": adjustMediaVolume(AudioManager.ADJUST_LOWER); return;
            case "volume-up": adjustMediaVolume(AudioManager.ADJUST_RAISE); return;
            default: return;
        }
    }

    @Override public void onCreate(Bundle state) {
        super.onCreate(state);
        audio = (AudioManager) getSystemService(AUDIO_SERVICE);
        setTitle("Kuba Audio");
        watchBluetooth();
        if (state != null) pendingReport = state.getString("pendingReport");
        mediaCard = new MediaCard(audio, main, payload -> {
            if (v4Ready && !destroyed) v4.evaluateJavascript("window.kubaMedia(" + payload + ")", null);
        });
        showV4();
        record("APP", "INICIADO", "Android " + Build.VERSION.RELEASE + "; SDK: " + Build.VERSION.SDK_INT);
        ensureConnectPermission();
    }

    private void ensureConnectPermission() {
        if (Build.VERSION.SDK_INT >= 31 && checkSelfPermission(Manifest.permission.BLUETOOTH_CONNECT) != PackageManager.PERMISSION_GRANTED) {
            requestPermissions(new String[]{Manifest.permission.BLUETOOTH_CONNECT}, REQUEST_CONNECT);
        } else {
            updateV4Connection();
            requestConnectionNoticePermission();
        }
    }

    private void requestConnectionNoticePermission() {
        if (Build.VERSION.SDK_INT < 33 ||
            checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) == PackageManager.PERMISSION_GRANTED) return;
        var preferences = getSharedPreferences("connection_notice", MODE_PRIVATE);
        if (preferences.getBoolean("permission_requested", false)) return;
        preferences.edit().putBoolean("permission_requested", true).apply();
        requestPermissions(new String[]{Manifest.permission.POST_NOTIFICATIONS}, REQUEST_CONNECTION_NOTICE);
    }
    private boolean hasConnectPermission() {
        return Build.VERSION.SDK_INT < 31 || checkSelfPermission(Manifest.permission.BLUETOOTH_CONNECT) == PackageManager.PERMISSION_GRANTED;
    }
    @Override public void onRequestPermissionsResult(int requestCode, String[] permissions, int[] results) {
        super.onRequestPermissionsResult(requestCode, permissions, results);
        boolean granted = results.length > 0 && results[0] == PackageManager.PERMISSION_GRANTED;
        if (requestCode == REQUEST_CONNECT) {
            if (granted) {
                updateV4Connection();
                requestConnectionNoticePermission();
            } else log("PERMISSAO", "NEGADA", "BLUETOOTH_CONNECT é necessária para listar e conectar");
        }
    }

    private BluetoothAdapter adapter() {
        BluetoothManager mgr = (BluetoothManager) getSystemService(Context.BLUETOOTH_SERVICE);
        return mgr == null ? null : mgr.getAdapter();
    }
    @FunctionalInterface
    private interface AncAction {
        String run(AncIdentity.Session session, BluetoothDevice target) throws IOException;
    }

    private void confirmAncRestore(boolean all) {
        BluetoothDevice target = v4Target;
        if (target == null || ancBusy()) return;
        new AlertDialog.Builder(this).setTitle(all ? "Restaurar tudo" : "Restaurar ganhos originais")
            .setMessage(all ? "Restaurar os ganhos originais e o modo Normal?"
                : "Restaurar os ganhos originais dos dois lados?")
            .setNegativeButton("Cancelar", null)
            .setPositiveButton("Restaurar", (dialog, which) -> {
                if (!target.equals(v4Target)) return;
                runAncOn(target, "ANC_RESTAURAR", (session, device) -> {
                    session.restoreGains();
                    pushV4Gains(device, session.readProfileGains(), true);
                    if (all) {
                        try { session.setMode(AncIdentity.Mode.NORMAL); rememberMode(device, AncIdentity.Mode.NORMAL); }
                        catch (IOException error) {
                            return "Ganhos originais conferidos. Modo Normal não confirmado: " + error.getMessage();
                        }
                    }
                    return all ? "Ganhos originais conferidos. Comando Normal confirmado."
                        : "Ganhos originais conferidos.";
                });
            }).show();
    }


    static boolean isMali2(BluetoothDevice device) {
        String name = bluetoothName(device);
        return name != null && name.toLowerCase(Locale.ROOT).matches(".*mali\\s*2(?:[^0-9].*)?");
    }

    private static String bluetoothName(BluetoothDevice device) {
        try {
            return device.getName();
        } catch (SecurityException denied) {
            return null;
        }
    }

    private boolean ancBusy() {
        return identitySocket != null;
    }

    private void rememberMode(BluetoothDevice target, AncIdentity.Mode mode) {
        confirmedModes.put(target.getAddress(), mode);
        main.post(() -> {
            if (target.equals(v4Target)) saveDeviceCache();
        });
    }

    private void confirmDiagnostic() {
        if (v4Target == null || ancBusy() || pendingReport != null) return;
        new AlertDialog.Builder(this).setTitle("Fazer diagnóstico?")
            .setMessage("O app vai verificar o fone e, em seguida, abrir a opção para salvar o relatório.")
            .setNegativeButton("Não", null)
            .setPositiveButton("Sim", (dialog, which) -> checkDevice(true))
            .show();
    }

    private void checkDevice(boolean export) {
        BluetoothDevice target = v4Target;
        if (target == null || ancBusy() || (export && pendingReport != null)) return;
        String name = bluetoothName(target);
        AncIdentity.Mode mode = confirmedModes.get(target.getAddress());
        String summary = (name == null ? "Kuba Mali 2" : name) + " · Bluetooth conectado"
            + "\nModo confirmado: " + (mode == null ? "indisponível" : mode.label);
        showDeviceDetails(summary + "\nConsultando o fone…");
        runAncOn(target, export ? "DIAGNOSTICO" : "DADOS_FONE", (session, device) -> {
            AncIdentity identity = session.identity;
            return "Protocolo ANC: " + identity.protocol + "\nFamília do chip: " + identity.family()
                + "\n" + session.readGains();
        }, result -> {
            String details = summary + "\n" + result;
            if (target.equals(v4Target)) showDeviceDetails(details);
            if (export) saveReport(name, details);
        });
    }

    private void showDeviceDetails(String details) {
        if (v4Ready && !destroyed) v4.evaluateJavascript("window.kubaDeviceDetails(" + JSONObject.quote(details) + ")", null);
    }

    private void runAncOn(BluetoothDevice target, String origin, AncAction action) {
        runAncOn(target, origin, action, null);
    }

    private void runAncOn(BluetoothDevice target, String origin, AncAction action,
                          java.util.function.Consumer<String> completed) {
        if (ancBusy()) {
            log(origin, "OCUPADO", "Encerre as outras sessões Bluetooth antes de consultar.");
            return;
        }
        try {
            if (!isMali2(target)) {
                log(origin, "ALVO_INCOMPATIVEL", "Selecione um Mali 2 emparelhado.");
                if (completed != null) completed.accept("Identidade Bluetooth não confirmada.");
                return;
            }
            BluetoothSocket socket = target.createRfcommSocketToServiceRecord(SPP_UUID);
            identitySocket = socket;
            java.util.concurrent.atomic.AtomicBoolean expired = new java.util.concurrent.atomic.AtomicBoolean();
            Runnable timeout = () -> {
                expired.set(true);
                log(origin, "TEMPO_LIMITE", "Operação interrompida. Releia o estado do fone se havia uma escrita em andamento.");
                closeIdentitySocket(socket);
            };
            log(origin, "CONSULTANDO", "Operação ANC via RFCOMM.");
            main.postDelayed(timeout, 20000);
            io.execute(() -> {
                String result;
                try {
                    socket.connect();
                    AncIdentity.Session session = AncIdentity.connect(socket.getInputStream(), socket.getOutputStream());
                    result = action.run(session, target);
                    if (!expired.get()) log(origin, "RESPOSTA_VALIDADA", result);
                } catch (IOException | SecurityException error) {
                    result = "Leitura ANC indisponível: " + error.getMessage();
                    if (!expired.get() && !destroyed) log(origin, "FALHA", result);
                } finally {
                    closeIdentitySocket(socket);
                    main.post(() -> {
                        main.removeCallbacks(timeout);
                        if (identitySocket == socket) identitySocket = null;
                        updateV4Connection();
                        if (!v4ControlsReady && syncAttempts == 0) syncConnectedDevice();
                    });
                }
                if (completed != null) {
                    String outcome = expired.get() ? "Tempo limite ao consultar o fone." : result;
                    main.post(() -> { if (!destroyed) completed.accept(outcome); });
                }
            });
        } catch (IOException | SecurityException error) {
            log(origin, "ERRO", String.valueOf(error.getMessage()));
            if (completed != null) completed.accept("Leitura ANC indisponível: " + error.getMessage());
        }
    }

    private static void closeIdentitySocket(BluetoothSocket socket) {
        if (socket == null) return;
        try { socket.close(); } catch (IOException ignored) { }
    }

    private void mediaKey(int code, String action) {
        if (audio == null) return;
        String before = audioSnapshot();
        try {
            audio.dispatchMediaKeyEvent(new KeyEvent(KeyEvent.ACTION_DOWN, code));
            audio.dispatchMediaKeyEvent(new KeyEvent(KeyEvent.ACTION_UP, code));
            log("ANDROID_MIDIA", "ENVIADO", action + "; antes=" + before);
            main.postDelayed(() -> log("ANDROID_MIDIA", "ESTADO_OBSERVADO",
                action + "; depois=" + audioSnapshot()), 600);
            main.postDelayed(mediaCard::update, 450);
        } catch (RuntimeException error) {
            log("ANDROID_MIDIA", "ERRO", action + "; " + error);
        }
    }

    private void adjustMediaVolume(int direction) {
        if (audio == null) return;
        String before = audioSnapshot();
        try {
            audio.adjustStreamVolume(AudioManager.STREAM_MUSIC, direction, AudioManager.FLAG_SHOW_UI);
            String action = direction == AudioManager.ADJUST_RAISE ? "AUMENTAR_VOLUME" : "DIMINUIR_VOLUME";
            log("ANDROID_MIDIA", "ENVIADO", action + "; antes=" + before);
            main.postDelayed(() -> log("ANDROID_MIDIA", "ESTADO_OBSERVADO",
                action + "; depois=" + audioSnapshot() + "; volumeFixo=" + audio.isVolumeFixed()), 600);
            mediaCard.update();
        } catch (RuntimeException error) {
            log("ANDROID_MIDIA", "ERRO", error.toString());
        }
    }

    private String audioSnapshot() {
        try {
            int cur = audio.getStreamVolume(AudioManager.STREAM_MUSIC);
            int max = audio.getStreamMaxVolume(AudioManager.STREAM_MUSIC);
            boolean active = audio.isMusicActive();
            return "volumeAndroid="+cur+"/"+max+"; musicaAtiva="+active;
        } catch (Exception e) { return "audioIndisponivel:"+e.getMessage(); }
    }
    void log(String source, String state, String note) { runOnUiThread(() -> { if (!destroyed) record(source,state,note); }); }
    private void record(String source, String state, String note) {
        try {
            JSONObject j = new JSONObject();
            j.put("timestampUtc", new SimpleDateFormat("yyyy-MM-dd'T'HH:mm:ss.SSS'Z'",Locale.US) {{ setTimeZone(java.util.TimeZone.getTimeZone("UTC")); }}.format(new Date()));
            j.put("elapsedRealtimeMs", android.os.SystemClock.elapsedRealtime());
            j.put("origin",source); j.put("status",state); j.put("detail",note == null ? "" : note);
            events.add(j);
            if (events.size() > EVENT_LIMIT) events.remove(0);
            publishV4(note);
        } catch (Exception ignored) { }
    }
    private void saveReport(String name, String details) {
        if (!foreground || destroyed) return;
        try {
            JSONObject report = new JSONObject()
                .put("appVersion", getPackageManager().getPackageInfo(getPackageName(), 0).versionName)
                .put("platform", "Android")
                .put("device", name == null ? "Kuba Mali 2" : name)
                .put("checkedAtUtc", java.time.Instant.now().toString())
                .put("details", details);
            pendingReport = report.toString(2);
            Intent intent = new Intent(Intent.ACTION_CREATE_DOCUMENT);
            intent.setType("application/json");
            intent.addCategory(Intent.CATEGORY_OPENABLE);
            intent.putExtra(Intent.EXTRA_TITLE, "kuba_mali2_diagnostico.json");
            startActivityForResult(intent, REQUEST_SAVE);
        } catch (Exception error) {
            pendingReport = null;
            publishV4("Não foi possível preparar o relatório: " + error.getMessage());
        }
    }

    @Override protected void onSaveInstanceState(Bundle state) {
        state.putString("pendingReport", pendingReport);
        super.onSaveInstanceState(state);
    }

    @Override protected void onActivityResult(int requestCode, int resultCode, Intent data) {
        super.onActivityResult(requestCode, resultCode, data);
        if (requestCode != REQUEST_SAVE) return;
        String report = pendingReport;
        pendingReport = null;
        if (resultCode != RESULT_OK || data == null || data.getData() == null || report == null) return;
        try (OutputStream stream = getContentResolver().openOutputStream(data.getData(), "wt")) {
            if (stream == null) throw new IOException("Não foi possível abrir o destino.");
            stream.write(report.getBytes(StandardCharsets.UTF_8));
            publishV4("Diagnóstico exportado.");
        } catch (IOException | SecurityException error) {
            publishV4("Falha ao exportar diagnóstico: " + error.getMessage());
        }
    }

    @Override protected void onStart() {
        super.onStart();
        foreground = true;
        if (v4Ready) {
            mediaCard.start();
            updateV4Connection();
            if (!v4ControlsReady && syncAttempts < 3) syncConnectedDevice();
        }
    }

    @Override protected void onStop() {
        foreground = false;
        main.removeCallbacks(refreshBattery);
        main.removeCallbacks(retrySync);
        mediaCard.stop();
        super.onStop();
    }
    @Override protected void onDestroy() {
        destroyed = true;
        mediaCard.stop();
        main.removeCallbacksAndMessages(null);
        if (bluetoothReceiverRegistered) unregisterReceiver(bluetoothReceiver);
        BluetoothAdapter bluetooth = adapter();
        if (bluetooth != null && a2dp != null) bluetooth.closeProfileProxy(BluetoothProfile.A2DP, a2dp);
        if (v4 != null) {
            v4.removeJavascriptInterface("KubaNative");
            if (v4.getParent() instanceof android.view.ViewGroup) {
                ((android.view.ViewGroup) v4.getParent()).removeView(v4);
            }
            v4.destroy();
        }
        closeIdentitySocket(identitySocket);
        io.shutdownNow();
        super.onDestroy();
    }
}
