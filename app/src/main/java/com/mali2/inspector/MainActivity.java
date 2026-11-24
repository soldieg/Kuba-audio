package com.mali2.inspector;

import android.Manifest;
import android.app.Activity;
import android.app.AlertDialog;
import android.bluetooth.BluetoothAdapter;
import android.bluetooth.BluetoothDevice;
import android.bluetooth.BluetoothManager;
import android.bluetooth.BluetoothProfile;
import android.bluetooth.BluetoothA2dp;
import android.bluetooth.BluetoothSocket;
import android.content.Context;
import android.content.BroadcastReceiver;
import android.content.IntentFilter;
import android.util.Log;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.graphics.Color;
import android.graphics.Typeface;
import android.media.AudioManager;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.view.WindowManager;
import android.widget.Button;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.Spinner;
import android.widget.ArrayAdapter;
import android.widget.TextView;

import org.json.JSONArray;
import org.json.JSONObject;

import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.charset.StandardCharsets;
import java.text.SimpleDateFormat;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.Date;
import java.util.Locale;
import java.util.Set;
import java.util.UUID;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

/**
 * Local-only Mali 2 diagnostic UI. Does not modify headphone settings or flash firmware.
 * The SDK is the ONLY part allowed to send read-only authenticated RCSP requests,
 * and only after explicit user confirmation. Raw SPP is read-only.
 */
public final class MainActivity extends Activity {
    private static final String MAC_KNOWN = "5C:89:9F:D4:8E:4E";
    private static final UUID SPP_UUID = UUID.fromString("00001101-0000-1000-8000-00805F9B34FB");
    private static final int REQUEST_CONNECT = 71;
    private static final int REQUEST_SCAN = 72;
    private static final int REQUEST_SAVE = 73;
    private static final int EVENT_LIMIT = 900;
    private static final String LOG_TAG = "CubaAudio";
    private final ExecutorService io = Executors.newSingleThreadExecutor();
    private final Handler main = new Handler(Looper.getMainLooper());
    private final ArrayList<JSONObject> events = new ArrayList<>();
    private final HashMap<String, Long> recentNoise = new HashMap<>();
    private int duplicateEventsSuppressed = 0;
    private boolean sdkTraceEnabled = false;
    private boolean receiverRegistered = false;
    private final BroadcastReceiver batteryReceiver = new BroadcastReceiver() {
        @Override public void onReceive(Context context, Intent intent) {
            if (selected == null || !hasConnectPermission()) return;
            try {
                BluetoothDevice target = Build.VERSION.SDK_INT >= 33
                    ? intent.getParcelableExtra(BluetoothDevice.EXTRA_DEVICE, BluetoothDevice.class)
                    : (BluetoothDevice) intent.getParcelableExtra(BluetoothDevice.EXTRA_DEVICE);
                if (target == null || !selected.getAddress().equalsIgnoreCase(target.getAddress())) return;
                int percent = intent.getIntExtra("android.bluetooth.device.extra.BATTERY_LEVEL", -1);
                if (percent < 0 || percent > 100 || percent == facts.androidOverall) return;
                facts.androidOverall = percent;
                log("ANDROID_BATTERY_BROADCAST", "NIVEL_REPORTADO_SO",
                    percent + "% recebido do Android; não é bateria individual");
            } catch (Exception e) { log("ANDROID_BATTERY_BROADCAST", "ERRO", summarizeError(e)); }
        }
    };
    private final ArrayList<BluetoothDevice> paired = new ArrayList<>();
    private final ArrayList<String> names = new ArrayList<>();
    private final ArrayList<String> observations = new ArrayList<>();
    private LinearLayout content;
    private TextView status, results, timeline;
    private Spinner deviceSpinner;
    private BluetoothDevice selected;
    private volatile BluetoothSocket rawSocket;
    private volatile boolean readingRaw = false;
    private long rawBytes = 0;
    private String rawState = "NAO_TESTADO";
    private String sdkState = "NAO_TESTADO";
    private boolean rawEverOpened = false;
    private final DeviceFacts facts = new DeviceFacts();
    private String lastSelectedAddress = "";
    private TextView factsPanel;
    private JieliBridge jieli;
    private AudioManager audio;
    private boolean monitorEnabled = false;
    private boolean destroyed = false;
    private boolean gestureWindowOpen = false;
    private String lastAudio = "";
    private final Runnable pollAudio = new Runnable() {
        @Override public void run() {
            if (destroyed || !monitorEnabled) return;
            String v = audioSnapshot();
            if (!v.equals(lastAudio)) {
                lastAudio = v;
                log("ANDROID_AUDIO", "MUDANCA_OBSERVADA", v);
            }
            main.postDelayed(this, 350);
        }
    };

    @Override public void onCreate(Bundle state) {
        super.onCreate(state);
        audio = (AudioManager) getSystemService(AUDIO_SERVICE);
        setTitle("Cuba Audio");
        buildScreen();
        record("APP", "INICIADO", "Android " + Build.VERSION.RELEASE + "; SDK: " + Build.VERSION.SDK_INT);
        ensureConnectPermission();
        try {
            IntentFilter filter = new IntentFilter("android.bluetooth.device.action.BATTERY_LEVEL_CHANGED");
            if (Build.VERSION.SDK_INT >= 33)
                registerReceiver(batteryReceiver, filter, Context.RECEIVER_EXPORTED);
            else registerReceiver(batteryReceiver, filter);
            receiverRegistered = true;
        } catch (Exception e) { record("ANDROID_BATTERY_BROADCAST", "NAO_DISPONIVEL", summarizeError(e)); }
    }

    private int dp(float value) { return Math.round(getResources().getDisplayMetrics().density * value); }
    private TextView txt(String text, int sp, int color, boolean bold) {
        TextView t = new TextView(this);
        t.setText(text); t.setTextSize(sp); t.setTextColor(color);
        t.setPadding(dp(2), dp(5), dp(2), dp(5));
        if (bold) t.setTypeface(Typeface.DEFAULT, Typeface.BOLD);
        return t;
    }
    private void title(String text) {
        TextView v = txt(text, 18, 0xFF26354D, true);
        v.setPadding(dp(2),dp(18),dp(2),dp(7)); content.addView(v);
    }
    private void paragraph(String text) {
        TextView v = txt(text, 13, 0xFF46566B, false); content.addView(v);
    }
    private void button(String label, Runnable action) {
        Button b = new Button(this); b.setAllCaps(false); b.setText(label);
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(-1, dp(50));
        lp.topMargin = dp(5); content.addView(b, lp);
        b.setOnClickListener(v -> action.run());
    }
    private void buildScreen() {
        ScrollView scroll = new ScrollView(this); scroll.setFillViewport(true); scroll.setBackgroundColor(0xFFF7F9FC);
        content = new LinearLayout(this); content.setOrientation(LinearLayout.VERTICAL);
        content.setPadding(dp(18), dp(15), dp(18), dp(26)); scroll.addView(content);
        setContentView(scroll);
        TextView header = txt("CUBA AUDIO  /  MALI 2", 24, 0xFF182C48, true);
        content.addView(header);
        paragraph("Android 8+ • Bluetooth Classic / JL_SPP / RCSP • coleta local, sem OTA e sem alterar o fone");
        title("1. Dispositivo emparelhado");
        deviceSpinner = new Spinner(this);
        content.addView(deviceSpinner, new LinearLayout.LayoutParams(-1, dp(56)));
        button("Atualizar fones emparelhados", this::listDevices);
        button("Selecionar este fone e ler dados Android", this::selectAndReadAndroid);
        title("2. Conexão real com o fone");
        paragraph("São testes distintos. Não abra SPP bruto e RCSP do SDK ao mesmo tempo. SPP bruto lê bytes, mas não envia nada.");
        button("Testar SPP puro — SOMENTE RECEBER", this::testRaw);
        button("Encerrar SPP puro", this::stopRaw);
        button("Conectar com SDK JieLi — SPP + autenticação", this::connectJieli);
        button("Consultar RCSP: identificação, bateria, EQ e modos", this::queryJieli);
        button("Desconectar SDK JieLi", this::disconnectJieli);
        button("Ativar / desativar log técnico JieLi (ADB)", this::toggleSdkTrace);
        title("3. Informações do fone e origem das leituras");
        paragraph("Bateria separada só é confirmada com resposta TWS/RCSP do fone. Android pode expor dados antigos ou metadados restritos. ? significa não disponível.");
        factsPanel = txt("Nenhuma leitura do fone.", 15, 0xFF15476E, true);
        content.addView(factsPanel);
        button("Atualizar bateria e metadados Android", this::selectAndReadAndroid);
        button("Consultar perfis A2DP/HFP conectados", this::readBluetoothProfiles);
        title("4. Controles sensíveis / modo jogo");
        paragraph("Marque UM gesto de cada vez e execute-o em até 3 segundos. Enquanto o teste está em andamento, outro gesto não é aceito. O monitor do Android não confirma um evento AVRCP nem o modo jogo do firmware.");
        button("Iniciar / parar monitor de áudio", this::toggleMonitor);
        String[] gestures = {
            "ESQUERDO · 1 toque (volume)", "DIREITO · 1 toque (volume)",
            "ESQUERDO · 2 toques (play/pausa)", "DIREITO · 2 toques (play/pausa)",
            "ESQUERDO · 3 toques (faixa)", "DIREITO · 3 toques (faixa)",
            "ESQUERDO · segurar (modo jogo)", "DIREITO · segurar (modo jogo)"
        };
        for (String gesture : gestures) button("Marcar: " + gesture, () -> markGesture(gesture));
        title("5. Evidências e relatório");
        status = txt("Aguardando permissão Bluetooth...", 15, 0xFF1F5076, true); content.addView(status);
        results = txt("Nenhum dado interno confirmado.", 13, 0xFF1D3348, false); content.addView(results);
        button("Exportar relatório JSON (sem enviar à internet)", this::saveReport);
        timeline = txt("Sem eventos.", 12, 0xFF4C5B6D, false); content.addView(timeline);
        updateUi();
    }

    private void ensureConnectPermission() {
        if (Build.VERSION.SDK_INT >= 31 && checkSelfPermission(Manifest.permission.BLUETOOTH_CONNECT) != PackageManager.PERMISSION_GRANTED) {
            requestPermissions(new String[]{Manifest.permission.BLUETOOTH_CONNECT}, REQUEST_CONNECT);
        } else listDevices();
    }
    private boolean hasConnectPermission() {
        return Build.VERSION.SDK_INT < 31 || checkSelfPermission(Manifest.permission.BLUETOOTH_CONNECT) == PackageManager.PERMISSION_GRANTED;
    }
    @Override public void onRequestPermissionsResult(int requestCode, String[] permissions, int[] results) {
        super.onRequestPermissionsResult(requestCode, permissions, results);
        boolean granted = results.length > 0 && results[0] == PackageManager.PERMISSION_GRANTED;
        if (requestCode == REQUEST_CONNECT) {
            if (granted) listDevices(); else log("PERMISSAO", "NEGADA", "BLUETOOTH_CONNECT é necessária para listar e conectar");
        } else if (requestCode == REQUEST_SCAN) {
            if (granted) startJieli(); else log("PERMISSAO", "NEGADA", "BLUETOOTH_SCAN necessária para caminho SDK neste aparelho");
        }
    }

    private BluetoothAdapter adapter() {
        BluetoothManager mgr = (BluetoothManager) getSystemService(Context.BLUETOOTH_SERVICE);
        return mgr == null ? null : mgr.getAdapter();
    }
    private void listDevices() {
        if (!hasConnectPermission()) { ensureConnectPermission(); return; }
        try {
            BluetoothAdapter adapter = adapter();
            if (adapter == null) { log("BLUETOOTH", "INEXISTENTE", "Android não disponibiliza adaptador"); return; }
            if (!adapter.isEnabled()) { log("BLUETOOTH", "DESLIGADO", "Ligue o Bluetooth e tente novamente"); return; }
            paired.clear(); names.clear();
            Set<BluetoothDevice> bond = adapter.getBondedDevices();
            if (bond != null) {
                for (BluetoothDevice dev : bond) {
                    String name = dev.getName();
                    if (name != null && name.toLowerCase(Locale.ROOT).contains("mali")) {
                        paired.add(dev); names.add(name + "  ·  " + dev.getAddress());
                    }
                }
            }
            if (paired.isEmpty()) names.add("Nenhum 'Mali' emparelhado — emparelhe nas Configurações Android");
            ArrayAdapter<String> spinnerAdapter = new ArrayAdapter<>(this, android.R.layout.simple_spinner_dropdown_item, names);
            deviceSpinner.setAdapter(spinnerAdapter);
            int preferred = -1;
            for (int i = 0; i < paired.size(); i++) if (MAC_KNOWN.equalsIgnoreCase(paired.get(i).getAddress())) preferred = i;
            if (preferred >= 0) deviceSpinner.setSelection(preferred);
            log("BLUETOOTH", "PAREADOS", "Fones com nome Mali=" + paired.size() + "; não são conexões RCSP");
        } catch (SecurityException err) { log("PERMISSAO", "ERRO", err.toString()); }
    }
    private boolean selectDevice() {
        int pos = deviceSpinner.getSelectedItemPosition();
        if (pos < 0 || pos >= paired.size()) { log("ALVO", "SEM_FONE", "Emparelhe o Mali 2 no Android primeiro"); return false; }
        BluetoothDevice incoming = paired.get(pos);
        if (!incoming.getAddress().equalsIgnoreCase(lastSelectedAddress)) {
            if (jieli != null) {
                try { jieli.disconnect(); } catch (Throwable ignored) { }
            }
            facts.resetTarget();
            lastSelectedAddress = incoming.getAddress();
            rawBytes = 0;
            rawEverOpened = false;
        }
        selected = incoming;
        log("ALVO", "SELECIONADO", selected.getName() + " / " + selected.getAddress());
        return true;
    }
    private void selectAndReadAndroid() {
        if (!hasConnectPermission()) { ensureConnectPermission(); return; }
        if (!selectDevice()) return;
        try {
            facts.readAndroid(selected);
            log("ANDROID_BATTERY", facts.androidOverall >= 0 ? "VALOR_REPORTADO_SO" : "NAO_DISPONIVEL",
                "Geral="+DeviceFacts.show(facts.androidOverall)+"; esquerdo="+DeviceFacts.show(facts.metadataLeft)
                +"; direito="+DeviceFacts.show(facts.metadataRight)+"; estojo="+DeviceFacts.show(facts.metadataCase)
                +"; valores separados são metadados opcionais do Android, NÃO resposta RCSP");
            if (!"NAO_DISPONIVEL".equals(facts.androidSoftware))
                log("ANDROID_SOFTWARE", "METADADO_SO", facts.androidSoftware+" (não confirma firmware RCSP)");
            android.os.ParcelUuid[] uuids = selected.getUuids();
            StringBuilder all = new StringBuilder();
            if (uuids != null) for (android.os.ParcelUuid p : uuids) all.append(p.toString()).append(";");
            log("ANDROID_UUID", "LISTA_CONHECIDA", all.length() == 0 ? "Sem lista UUID/cache" : all.toString());
            log("ANDROID_A2DP_HFP", "NAO_E_CODEC_ATIVO", "bondState=" + selected.getBondState() + " type=" + selected.getType());
            readBluetoothProfiles();
        } catch (Exception e) { log("ANDROID_BATTERY", "ERRO", e.toString()); }
    }

    /** Public Android profile API: confirms audio/call profile connection, NOT RCSP or codec. */
    private void readBluetoothProfiles() {
        if (!hasConnectPermission()) { ensureConnectPermission(); return; }
        if (selected == null && !selectDevice()) return;
        BluetoothAdapter a = adapter();
        if (a == null || !a.isEnabled()) { log("ANDROID_PROFILE", "INDISPONIVEL", "Bluetooth desligado"); return; }
        final BluetoothDevice target = selected;
        for (final int which : new int[]{BluetoothProfile.A2DP, BluetoothProfile.HEADSET}) {
            final String name = which == BluetoothProfile.A2DP ? "A2DP" : "HFP_HEADSET";
            final AtomicBoolean deliberatelyClosed = new AtomicBoolean(false);
            try {
                boolean requested = a.getProfileProxy(this, new BluetoothProfile.ServiceListener() {
                    @Override public void onServiceConnected(int profile, BluetoothProfile proxy) {
                        try {
                            int state = proxy.getConnectionState(target);
                            boolean isActive = state == BluetoothProfile.STATE_CONNECTED;
                            String extra = "";
                            if (proxy instanceof BluetoothA2dp && isActive)
                                extra = "; transmissaoA2DP="+((BluetoothA2dp)proxy).isA2dpPlaying(target);
                            log("ANDROID_PROFILE_"+name, isActive ? "CONECTADO" : "NAO_CONECTADO",
                                "estado="+state+extra+" (perfil Android; não é conexão RCSP nem codec negociado)");
                        } catch (Throwable e) {
                            log("ANDROID_PROFILE_"+name, "ERRO", summarizeError(e));
                        } finally {
                            try { deliberatelyClosed.set(true); adapter().closeProfileProxy(profile, proxy); } catch (Exception ignored) {}
                        }
                    }
                    @Override public void onServiceDisconnected(int profile) {
                        // Closing a proxy deliberately is NOT a headset disconnection.
                        if (!deliberatelyClosed.get())
                            log("ANDROID_PROFILE_"+name, "PROXY_DESCONECTADO", "Proxy de consulta removido; não comprova desconexão do fone");
                    }
                }, which);
                if (!requested) log("ANDROID_PROFILE_"+name, "INDISPONIVEL", "Sistema recusou a consulta do perfil");
            } catch (Throwable e) { log("ANDROID_PROFILE_"+name, "ERRO", summarizeError(e)); }
        }
    }

    private void testRaw() {
        if (!hasConnectPermission()) { ensureConnectPermission(); return; }
        if (readingRaw || rawSocket != null || "CONECTANDO".equals(rawState)) {
            log("SPP", "JA_ATIVO", "Feche antes de tentar novamente"); return;
        }
        if ("CONECTADO".equals(sdkState) || "CONECTANDO".equals(sdkState)) { log("SPP", "BLOQUEADO", "Desconecte o SDK JieLi primeiro"); return; }
        if (!selectDevice()) return;
        new AlertDialog.Builder(this).setTitle("Abrir SPP somente leitura?")
            .setMessage("Este teste abre um socket RFCOMM autenticado pelo pareamento Android. Ele NÃO envia comandos RCSP, não altera o fone e pode competir com conexões de outros aplicativos.")
            .setNegativeButton("Cancelar", null)
            .setPositiveButton("Abrir", (d,w) -> io.execute(() -> {
                BluetoothSocket sock = null;
                try {
                    rawState = "CONECTANDO"; runOnUiThread(this::updateUi);
                    sock = selected.createRfcommSocketToServiceRecord(SPP_UUID);
                    rawSocket = sock;
                    sock.connect();
                    readingRaw = true; rawState = "ABERTO"; rawEverOpened = true;
                    log("SPP", "SOCKET_ABERTO", "Socket RFCOMM estabelecido, aguardando RX; isto não comprova RCSP");
                    InputStream in = sock.getInputStream();
                    byte[] buf = new byte[1024];
                    while (readingRaw) {
                        int n = in.read(buf);
                        if (n < 0) break;
                        rawBytes += n;
                        log("SPP_RX", "BYTES_RECEBIDOS", "n=" + n + "; total=" + rawBytes + "; amostra=" + hex(buf, n));
                    }
                } catch (Exception e) {
                    if (readingRaw || rawState.equals("CONECTANDO")) log("SPP", "ERRO", e.getClass().getSimpleName() + ": " + e.getMessage());
                } finally {
                    readingRaw = false;
                    try { if (sock != null) sock.close(); } catch (IOException ignored) { }
                    rawSocket = null;
                    rawState = "FECHADO";
                    log("SPP", "FECHADO", "bytesRX=" + rawBytes + "; historicoSocketAberto="+rawEverOpened);
                }
            })).show();
    }
    private String hex(byte[] b, int n) {
        StringBuilder s = new StringBuilder();
        int cap = Math.min(32, n);
        for (int i=0;i<cap;i++) s.append(String.format(Locale.ROOT, "%02X", b[i] & 0xff));
        if (n > cap) s.append("... [AMOSTRA LIMITADA]");
        return s.toString();
    }
    private void stopRaw() {
        readingRaw = false;
        BluetoothSocket sock = rawSocket;
        try { if (sock != null) sock.close(); } catch (Exception ignored) { }
        log("SPP", "PARAR_SOLICITADO", "Fechamento de socket solicitado");
    }
    private void connectJieli() {
        if (!hasConnectPermission()) { ensureConnectPermission(); return; }
        if (readingRaw || rawSocket != null) {
            log("RCSP", "BLOQUEADO", "SPP bruto ainda aberto; encerre a conexão e aguarde FECHADO"); return;
        }
        if (!selectDevice()) return;
        if (Build.VERSION.SDK_INT >= 31 && checkSelfPermission(Manifest.permission.BLUETOOTH_SCAN) != PackageManager.PERMISSION_GRANTED) {
            new AlertDialog.Builder(this).setTitle("Permissão adicional")
                .setMessage("O SDK da JieLi pode utilizar descoberta Bluetooth para estabelecer sua conexão. O app não coleta localização.")
                .setNegativeButton("Cancelar", null)
                .setPositiveButton("Permitir", (d,w)->requestPermissions(new String[]{Manifest.permission.BLUETOOTH_SCAN},REQUEST_SCAN)).show();
            return;
        }
        startJieli();
    }
    private void toggleSdkTrace() {
        if (sdkTraceEnabled) {
            try { com.jieli.bluetooth.utils.JL_Log.configureLog(getApplicationContext(), false, false); }
            catch (Throwable e) { log("SDK_DEBUG", "ERRO_DESLIGAR", summarizeError(e)); }
            sdkTraceEnabled = false;
            log("SDK_DEBUG", "DESATIVADO", "Log técnico JieLi desativado");
            return;
        }
        new AlertDialog.Builder(this).setTitle("Diagnóstico avançado do SDK")
            .setMessage("O SDK pode registrar quadros Bluetooth e dados de autenticação no Logcat do aparelho. Não compartilhe logs brutos sem revisar. O aplicativo não faz upload.")
            .setNegativeButton("Cancelar", null)
            .setPositiveButton("Ativar", (d,w) -> {
                try {
                    com.jieli.bluetooth.utils.JL_Log.setTagPrefix("cuba");
                    com.jieli.bluetooth.utils.JL_Log.configureLog(getApplicationContext(), true, false);
                    sdkTraceEnabled = true;
                    log("SDK_DEBUG", "ATIVADO", "JieLi SDK -> Logcat, sem salvar arquivo por padrão");
                } catch (Throwable e) { log("SDK_DEBUG", "ERRO", summarizeError(e)); }
            }).show();
    }
    private void startJieli() {
        if (selected == null) return;
        new AlertDialog.Builder(this).setTitle("Autenticação oficial JieLi")
            .setMessage("Conectar pelo SDK oficial usando BluetoothOption.PREFER_SPP e autenticação ativada. Essa etapa utiliza pacotes de negociação do SDK, mas nenhuma gravação, OTA ou alteração de configuração.")
            .setNegativeButton("Cancelar", null)
            .setPositiveButton("Conectar", (d,w) -> {
                try {
                    for (String dep : new String[]{"androidx.collection.ArrayMap", "androidx.core.app.ActivityCompat",
                        "androidx.core.content.ContextCompat", "com.jieli.bluetooth.impl.rcsp.RCSPController"}) {
                        try { Class.forName(dep); }
                        catch (Throwable missing) {
                            sdkState = "ERRO_DEPENDENCIA";
                            log("RCSP_DEPENDENCIA", "AUSENTE", dep + ": " + summarizeError(missing));
                            return;
                        }
                    }
                    log("RCSP_DEPENDENCIA", "OK", "AndroidX e RCSPController presentes");
                    if (jieli == null) jieli = new JieliBridge(this, this::log);
                    sdkState = "CONECTANDO";
                    jieli.connect(selected);
                } catch (Throwable e) {
                    sdkState="ERRO";
                    log("RCSP", "ERRO_INICIALIZACAO", summarizeError(e));
                }
            }).show();
    }
    private void queryJieli() {
        if (jieli == null || !jieli.isConnected()) {
            log("RCSP", "SEM_CONEXAO", "A conexão SDK precisa ser confirmada antes das consultas"); return;
        }
        new AlertDialog.Builder(this).setTitle("Consultar informações internas?")
            .setMessage("Envia apenas comandos documentados de LEITURA usando a sessão JieLi. Identificação, bateria, volume, EQ, ANC, configurações de gestos e detecção de uso, caso suportados.")
            .setNegativeButton("Cancelar", null)
            .setPositiveButton("Consultar", (d,w) -> {
                try { jieli.queryAll(); } catch (Throwable e) { log("RCSP", "ERRO_CONSULTA", e.toString()); }
            }).show();
    }
    private void disconnectJieli() {
        if (jieli != null) {
            try { jieli.disconnect(); } catch(Throwable e) { log("RCSP", "ERRO_DESCONECTAR", e.toString()); }
        }
        sdkState="FECHADO";
        log("RCSP", "FECHADO", "Desconexão solicitada");
    }
    void sdkConnected(boolean connected) { sdkState = connected ? "CONECTADO" : "DESCONECTADO"; updateUi(); }
    void sdkTimeout() { if ("CONECTANDO".equals(sdkState)) { sdkState="TEMPO_ESGOTADO"; updateUi(); } }
    void rcspDeviceInfo(String summary, String fw, String game) {
        facts.rcspIdentityResponded = true;
        facts.rcspIdentity = summary;
        if (fw != null && !fw.isEmpty()) facts.firmware = fw;
        if (game != null && !game.isEmpty()) facts.gameMode = game;
        updateUi();
    }
    void rcspTwsInfo(int l,int r,int c) {
        facts.rcspSettingsResponded = true;
        facts.rcspLeft = l>=0 && l<=100?l:-1;
        facts.rcspRight = r>=0 && r<=100?r:-1;
        facts.rcspCase = c>=0 && c<=100?c:-1;
        updateUi();
    }
    void rcspBattery(Object raw) { facts.rcspBatteryCallback = true; facts.rcspBatteryDetail=String.valueOf(raw); updateUi(); }
    void rcspAnc(Object mode) { facts.ancMode = String.valueOf(mode); updateUi(); }
    void rcspEq(Object info) { facts.eqInfo = String.valueOf(info); updateUi(); }
    private static String summarizeError(Throwable err) {
        StringBuilder sb = new StringBuilder();
        for (Throwable e=err; e!=null && sb.length()<650; e=e.getCause()) {
            if (sb.length()>0) sb.append(" | caused by ");
            sb.append(e.getClass().getName()).append(": ").append(e.getMessage());
        }
        return sb.toString();
    }

    private void toggleMonitor() {
        monitorEnabled = !monitorEnabled;
        getWindow().setFlags(monitorEnabled ? WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON : 0,
            WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        main.removeCallbacks(pollAudio);
        lastAudio = "";
        log("MONITOR", monitorEnabled ? "INICIADO" : "PARADO", "Amostragem a cada 350 ms enquanto a tela está aberta");
        if (monitorEnabled) main.post(pollAudio);
    }
    private String audioSnapshot() {
        try {
            int cur = audio.getStreamVolume(AudioManager.STREAM_MUSIC);
            int max = audio.getStreamMaxVolume(AudioManager.STREAM_MUSIC);
            boolean active = audio.isMusicActive();
            return "volumeAndroid="+cur+"/"+max+"; musicaAtiva="+active;
        } catch (Exception e) { return "audioIndisponivel:"+e.getMessage(); }
    }
    private void markGesture(String gesture) {
        if (gestureWindowOpen) {
            log("GESTO_MANUAL", "AGUARDE", "Ainda há um gesto em observação; não sobreponha testes");
            return;
        }
        if (!monitorEnabled) toggleMonitor();
        gestureWindowOpen = true;
        final String before = audioSnapshot();
        log("GESTO_MANUAL", "JANELA_INICIADA", gesture + "; antes=" + before + "; realize gesto agora");
        main.postDelayed(() -> log("GESTO_AMOSTRA_1S", "AMOSTRA",
            gesture + "; depois=" + audioSnapshot()), 1000);
        main.postDelayed(() -> {
            String after = audioSnapshot();
            log("GESTO_AMOSTRA_3S", before.equals(after) ? "SEM_MUDANCA_ANDROID" : "MUDANCA_ANDROID",
                gesture + "; antes=" + before + "; depois=" + after +
                "; efeito no Android não comprova a origem Bluetooth");
            gestureWindowOpen = false;
            if (gesture.contains("segurar") && !destroyed) {
                new AlertDialog.Builder(this).setTitle("Modo jogo (confirmação manual)")
                    .setMessage("Você ouviu um aviso do modo jogo no fone? A resposta é uma observação manual, NÃO estado confirmado pelo firmware.")
                    .setPositiveButton("Sim", (d,w)->log("MODO_JOGO_MANUAL","SIM",gesture))
                    .setNegativeButton("Não / não sei", (d,w)->log("MODO_JOGO_MANUAL","NAO_CONFIRMADO",gesture)).show();
            }
        }, 3000);
    }
    interface EventSink { void emit(String origin,String state,String note); }
    void log(String source, String state, String note) { runOnUiThread(() -> record(source,state,note)); }
    private void record(String source, String state, String note) {
        try {
            boolean noisy = source.equals("ALVO") || source.equals("ANDROID_UUID") || source.equals("ANDROID_BATTERY")
                || source.equals("ANDROID_A2DP_HFP") || source.startsWith("ANDROID_PROFILE_");
            if (noisy) {
                String key = source + "\u0001" + state + "\u0001" + String.valueOf(note);
                long now = android.os.SystemClock.elapsedRealtime();
                Long previous = recentNoise.get(key);
                if (previous != null && now - previous < 12000L) { duplicateEventsSuppressed++; return; }
                if (recentNoise.size() > 150) recentNoise.clear();
                recentNoise.put(key, now);
            }
            JSONObject j = new JSONObject();
            j.put("timestampUtc", new SimpleDateFormat("yyyy-MM-dd'T'HH:mm:ss.SSS'Z'",Locale.US) {{ setTimeZone(java.util.TimeZone.getTimeZone("UTC")); }}.format(new Date()));
            j.put("origin",source); j.put("status",state); j.put("detail",note == null ? "" : note);
            events.add(j);
            if (events.size() > EVENT_LIMIT) events.remove(0);
            String safeDetail = String.valueOf(note).replace('\r', ' ').replace('\n', ' ');
            Log.i(LOG_TAG, source + "/" + state + " " + safeDetail.substring(0, Math.min(380, safeDetail.length())));
            updateUi();
        } catch (Exception ignored) { }
    }
    private void updateUi() {
        if (status == null || results == null || timeline == null) return;
        status.setText("SPP atual: " + rawState + " | já abriu: " + rawEverOpened
            + " | RX: " + rawBytes + " bytes | SDK: " + sdkState);
        if (factsPanel != null) factsPanel.setText(facts.summary());
        StringBuilder info = new StringBuilder();
        info.append("Alvo: ").append(selected == null ? "não selecionado" : selected.getName()+" / "+selected.getAddress());
        info.append("\nFonte atual: Android + respostas reais JieLi, se houver.\n");
        for (int i=events.size()-1;i>=0 && i>events.size()-7;i--) {
            JSONObject e = events.get(i);
            if (e.optString("origin").startsWith("RCSP_")) {
                info.append(e.optString("origin")).append(": ").append(e.optString("detail")).append("\n");
            }
        }
        results.setText(info.toString());
        StringBuilder tail = new StringBuilder("Últimos eventos:\n");
        for (int i=events.size()-1, c=0;i>=0 && c<25;i--,c++) {
            JSONObject x=events.get(i);
            tail.append(x.optString("timestampUtc").substring(11,23)).append("  ")
                .append(x.optString("origin")).append(" / ").append(x.optString("status"))
                .append("\n  ").append(x.optString("detail")).append("\n");
        }
        timeline.setText(tail.toString());
    }
    private void saveReport() {
        Intent intent = new Intent(Intent.ACTION_CREATE_DOCUMENT);
        intent.setType("application/json"); intent.addCategory(Intent.CATEGORY_OPENABLE);
        intent.putExtra(Intent.EXTRA_TITLE,"mali2_android_diagnostico.json");
        startActivityForResult(intent, REQUEST_SAVE);
    }
    @Override protected void onActivityResult(int requestCode, int resultCode, Intent data) {
        super.onActivityResult(requestCode,resultCode,data);
        if (requestCode != REQUEST_SAVE || resultCode != RESULT_OK || data == null || data.getData() == null) return;
        Uri uri = data.getData();
        try {
            JSONObject out = new JSONObject();
            String version = getPackageManager().getPackageInfo(getPackageName(),0).versionName;
            out.put("appVersion",version); out.put("platform","Android");
            out.put("diagnosticSchema",3);
            out.put("selectedMac", selected == null ? JSONObject.NULL : selected.getAddress());
            out.put("sppState",rawState);out.put("sppEverOpened",rawEverOpened);
            out.put("sppBytesReceived",rawBytes);
            out.put("rcspTransportStatus",sdkState);
            out.put("rcspIdentityConfirmed",facts.rcspIdentityResponded);
            out.put("rcspTwsSettingsConfirmed",facts.rcspSettingsResponded);
            out.put("deviceMeasurements",facts.asJson());
            out.put("confirmedInternalData", facts.rcspIdentityResponded || facts.rcspSettingsResponded
                 ? "Algumas respostas RCSP recebidas; examinar deviceMeasurements" : "NENHUMA RESPOSTA RCSP CONFIRMADA");
            out.put("note","Medição Android não é prova de bateria interna; SDK genérico não confirma suporte do modelo.");
            out.put("suppressedRepeatedEvents",duplicateEventsSuppressed);
            out.put("jieliSdkDebugLogcatEnabled",sdkTraceEnabled);
            out.put("events",new JSONArray(events));
            OutputStream stream = getContentResolver().openOutputStream(uri);
            if (stream == null) throw new IOException("Não foi possível abrir destino");
            try (OutputStream os=stream) { os.write(out.toString(2).getBytes(StandardCharsets.UTF_8)); }
            log("EXPORTACAO","SALVA","JSON exportado por escolha do usuário");
        } catch (Exception e) { log("EXPORTACAO","ERRO",e.toString()); }
    }
    @Override protected void onDestroy() {
        destroyed=true; monitorEnabled=false;main.removeCallbacks(pollAudio);
        stopRaw();
        if (receiverRegistered) try { unregisterReceiver(batteryReceiver); } catch (Exception ignored) {}
        if (jieli!=null) try {jieli.close();} catch(Throwable ignored){}
        io.shutdownNow();
        super.onDestroy();
    }
}