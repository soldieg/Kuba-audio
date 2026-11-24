package com.mali2.inspector;

import android.bluetooth.BluetoothDevice;
import org.json.JSONObject;
import java.lang.reflect.Method;
import java.nio.charset.StandardCharsets;
import java.util.Locale;

/** Keeps confirmed measurements separate from optional Android metadata and guesses.
 * Android BluetoothDevice.getMetadata/getBatteryLevel are system APIs on many versions;
 * reflection is a best-effort diagnostic only and may be blocked by Android 16.
 */
final class DeviceFacts {
    int androidOverall = -1;
    int metadataLeft = -1, metadataRight = -1, metadataCase = -1;
    int rcspLeft = -1, rcspRight = -1, rcspCase = -1;
    boolean rcspSettingsResponded = false;
    boolean rcspIdentityResponded = false;
    boolean rcspBatteryCallback = false;
    String androidSoftware = "NAO_DISPONIVEL";
    String androidManufacturer = "NAO_DISPONIVEL";
    String androidModel = "NAO_DISPONIVEL";
    String rcspIdentity = "NAO_CONFIRMADA";
    String firmware = "NAO_CONFIRMADO";
    String rcspBatteryDetail = "NAO_DISPONIVEL";
    String gameMode = "NAO_CONFIRMADO";
    String ancMode = "NAO_CONFIRMADO";
    String eqInfo = "NAO_CONFIRMADO";

    private static int percentage(Object value) {
        if (value == null) return -1;
        try {
            int n = Integer.parseInt(String.valueOf(value).trim());
            return n >= 0 && n <= 100 ? n : -1;
        } catch (NumberFormatException e) { return -1; }
    }
    static String show(int value) { return value < 0 ? "?" : value + "%"; }
    static String showRcsp(int value) {
        if (value < 0) return "?";
        return value == 0 ? "0% (pode indicar fone/estojo offline)" : value + "%";
    }
    private static String redact(String input) {
        if (input == null || input.isEmpty()) return "NAO_DISPONIVEL";
        input = input.replaceAll("[\\p{Cntrl}]", " ").trim();
        return input.length() > 140 ? input.substring(0, 140) : input;
    }
    private static Object getter(Object target, String name, Class<?>... params) {
        try {
            Method f = target.getClass().getMethod(name, params);
            return f.invoke(target);
        } catch (ReflectiveOperationException | SecurityException | LinkageError ignored) { return null; }
    }
    private static String metadata(BluetoothDevice dev, int key) {
        Object v;
        // Optional @SystemApi, accessed only if the OS permits it.
        try {
            Method m = BluetoothDevice.class.getMethod("getMetadata", int.class);
            v = m.invoke(dev, key);
        } catch (ReflectiveOperationException | SecurityException | LinkageError ignored) { return null; }
        if (v instanceof byte[]) return redact(new String((byte[]) v, StandardCharsets.UTF_8));
        if (v instanceof String) return redact((String) v);
        return null;
    }
    void readAndroid(BluetoothDevice dev) {
        androidOverall = -1;
        metadataLeft = metadataRight = metadataCase = -1;
        androidSoftware = androidManufacturer = androidModel = "NAO_DISPONIVEL";
        if (dev == null) return;
        Object overall = getter(dev, "getBatteryLevel"); // hidden on some Android builds
        androidOverall = percentage(overall);
        metadataLeft = percentage(metadata(dev, 10));
        metadataRight = percentage(metadata(dev, 11));
        metadataCase = percentage(metadata(dev, 12));
        String m = metadata(dev, 0); if (m != null) androidManufacturer = m;
        m = metadata(dev, 1); if (m != null) androidModel = m;
        m = metadata(dev, 2); if (m != null) androidSoftware = m;
    }
    void resetTarget() {
        androidOverall = metadataLeft = metadataRight = metadataCase = -1;
        rcspLeft = rcspRight = rcspCase = -1;
        rcspIdentityResponded = rcspSettingsResponded = rcspBatteryCallback = false;
        androidSoftware = androidManufacturer = androidModel = "NAO_DISPONIVEL";
        rcspIdentity = "NAO_CONFIRMADA";
        firmware = "NAO_CONFIRMADO";
        rcspBatteryDetail = "NAO_DISPONIVEL";
        gameMode = "NAO_CONFIRMADO";
        ancMode = "NAO_CONFIRMADO";
        eqInfo = "NAO_CONFIRMADO";
    }
    String summary() {
        String l = rcspSettingsResponded ? showRcsp(rcspLeft) + " [RCSP/TWS]" : metadataLeft >= 0 ? show(metadataLeft) + " [Android, experimental]" : "? (sem leitura)";
        String r = rcspSettingsResponded ? showRcsp(rcspRight) + " [RCSP/TWS]" : metadataRight >= 0 ? show(metadataRight) + " [Android, experimental]" : "? (sem leitura)";
        String c = rcspSettingsResponded ? showRcsp(rcspCase) + " [RCSP/TWS]" : metadataCase >= 0 ? show(metadataCase) + " [Android, experimental]" : "? (sem leitura)";
        return "Bateria geral Android: " + show(androidOverall) + " (último nível conhecido)" +
            "\nEsquerdo: " + l + "\nDireito: " + r + "\nEstojo: " + c +
            "\nFirmware RCSP: " + firmware + "\nSoftware (metadado Android): " + androidSoftware +
            "\nModelo/metadado: " + androidModel + " / " + androidManufacturer +
            "\nModo jogo: " + gameMode + "\nANC: " + ancMode + "\nEQ: " + eqInfo +
            "\nResposta real de identificação RCSP: " + (rcspIdentityResponded ? "SIM" : "NÃO") +
            "\nResposta real de configurações TWS: " + (rcspSettingsResponded ? "SIM" : "NÃO");
    }
    JSONObject asJson() {
        JSONObject o = new JSONObject();
        try {
            o.put("androidOverallBattery", nullable(androidOverall));
            o.put("androidMetadata", new JSONObject().put("left",nullable(metadataLeft))
                .put("right",nullable(metadataRight)).put("case",nullable(metadataCase))
                .put("software",androidSoftware).put("manufacturer",androidManufacturer).put("model",androidModel));
            o.put("rcspEarbuds", new JSONObject().put("settingsResponse",rcspSettingsResponded)
                .put("left",rcspSettingsResponded?nullable(rcspLeft):JSONObject.NULL)
                .put("right",rcspSettingsResponded?nullable(rcspRight):JSONObject.NULL)
                .put("case",rcspSettingsResponded?nullable(rcspCase):JSONObject.NULL));
            o.put("rcspIdentityConfirmed",rcspIdentityResponded);
            o.put("rcspFirmware",firmware);
            o.put("rcspBatteryCallbackObserved",rcspBatteryCallback);
            o.put("rcspBatteryDetail",rcspBatteryDetail);
            o.put("gameMode",gameMode).put("ancMode",ancMode).put("eq",eqInfo);
        } catch (org.json.JSONException ignored) { }
        return o;
    }
    private static Object nullable(int value) { return value < 0 ? JSONObject.NULL : value; }
}