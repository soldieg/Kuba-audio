# Kuba Mali 2 investigation

[Ler em português](README.md) · [What's new and feature status](NOVIDADES.md#whats-new-and-feature-status) · [Build and testing](COMPILACAO.en.md)

The manufacturer's documentation describes the retail product. Bench captures and replies describe the maintainer's test unit. The source shows which operations shipped in each app.

## How the functions were identified

1. **Identity and transport.** Compared paired devices, Classic Bluetooth services, and audio outputs. Windows reported the `JL_SPP` serial port and RFCOMM opened successfully. The JieLi SDK trials did not establish a verified RCSP application session on the test unit. The current controls use the ANC diagnostic interface.
2. **Protocol identity.** `0x04` returned ANC protocol `V2.1.1`. `0x39` returned family code `0x07`, interpreted as JieLi JL710N. The client checks header, sequence, length, and CRC‑16 before accepting replies. The web panel checks both values before enabling writes. This identifies a compatible profile, without identifying an individual unit or its retail firmware version.
3. **Modes.** Physical gestures and app requests were compared for Normal, Noise Cancellation, and Transparency. The device acknowledged each supported request and the acoustic change was audible. The interface shows the last confirmed request in the session. Independent readback of the active mode remains unverified.
4. **Gain.** Read baseline values, changed known fields and read back both sides. Cancellation uses feed-forward (FF) gain. Transparency uses its own fields. Restore uses the test unit's reference values. The native apps can remember a confirmed mode and gains for the same earbuds.
5. **Reports and battery.** The OS supplies overall battery when it can attribute a reading to the earbuds. ANC replies supply the identity and gain values. The apps can also read observed ANC filter coefficients. On Android, the user confirms diagnostics and chooses where the JSON is saved.
6. **Media and notifications.** The Windows and Android apps use their OS media and volume controls. Android's connection banner uses a Bluetooth A2DP event, a permission to post notifications where required, and no resident service. Reading third-party media sessions is a separate permission.
7. **Game Mode.** The manufacturer documents the left-earbud touch gesture. Passive HCI, L2CAP, and AVDTP analysis did not identify an attributable delay reading or a verified command to toggle Game Mode. See the [bench procedure and offline tool](MODO-JOGO.en.md).
8. **Open work.** The manufacturer's published curve measures acoustic response. ANC coefficients describe noise cancellation. Access to the internal music EQ, separate battery levels, and software controls for wind reduction and multipoint remains unverified. Exploratory operations outside the shipped controls caused temporary audio changes on the test unit.

9. **Files and parameters.** In December 2026, reads revealed a 496-byte filter bank and a 236-byte file of gains and options. Parameters `0x00` to `0xFF` were queried. The earbuds answered for gains and microphone calibration, and refused the rest. Names come from the chip's public SDK and do not prove what the manufacturer compiled.
10. **Channel limits.** There is no known command for voice prompts, the internal equalizer, Game Mode, or touch mode order. The earbuds do not report mode changes made by touch. The beta equalizer runs on the computer or phone.

The full list is in [Known earbud functions, in Portuguese](FUNCOES-DO-FONE.md).

## Known commands and open questions

| Function | Evidence | Status |
| --- | --- | --- |
| Normal, ANC, Transparency | Commands `0x13`, `0x14`, `0x15`, acknowledged and checked by listening | Windows, Android, and Web |
| Read and write gain | `0x2A` reads by field, `0x29` writes by field, and `0x2C` returned a table in bench testing | Paired gain controls in Windows, Android, and Web |
| ANC identity | `0x04` reads protocol version, `0x39` reads the family code | Compatibility check in Android and Web, queries available in Windows |
| Coefficient size | `0x30` returned the byte count | Bench diagnostic |
| ANC curves | File reads observed using `0x34` and `0x35` | Windows and Android |
| Overall battery | OS reading when available and attributable | Windows and Android |
| Media and system volume | OS media APIs | Windows and Android |
| Game Mode | Physical gesture documented. App control and latency difference unverified. | Research |
| Music EQ | No confirmed access to internal bands or presets | No known command. The beta equalizes on the computer or phone |
| Per-earbud and case battery, active mode, custom gestures, wind reduction, and multipoint | No validated read or control. Physical gestures and multipoint are described by the manufacturer. | Research |
| Retail firmware version | ANC protocol and chip family are known. The firmware version is unconfirmed. | Unknown |

## Browser controls

The [web panel](https://soldieg.github.io/Kuba-audio/controles/?lang=en) uses Web Serial over Bluetooth Classic on HTTPS. Pair the earbuds in your system first and select their SPP port. The panel checks the profile before allowing changes, verifies gain writes by reading them back, and attempts recovery when a write fails. It uses the Android app's range of −30 to +3 dB for ANC and −30 to 0 dB for transparency.

The web panel switches modes, reads and restores gains, shows ANC identity, and exports local diagnostics. Use the native apps for OS battery, system media, and system volume. The browser also lacks the stable device identity needed to reapply saved settings to the same unit automatically.

Chrome added Bluetooth Web Serial in version 117 on desktop and 138 on Android. Actual availability depends on the browser, operating system, and whether the paired earbuds expose an SPP port. [Chrome desktop](https://developer.chrome.com/blog/serial-over-bluetooth) · [Chrome Android](https://developer.chrome.com/release-notes/138#web_serial_over_bluetooth_on_android)

## Source and references

- [Windows app](../Kuba-Audio-Windows/src), [Windows support library](../Investigacao_Firmware_Mali2/Aplicativo_Windows/src), [Android app](../Kuba-Control-Android/app/src/main/java/com/mali2/inspector), [Web protocol](../docs/controles/anc.mjs), and [Web UI](../docs/controles/controls.mjs).
- Kuba Audio [product page](https://kuba.audio/products/mali-2), [manual](https://cdn.shopify.com/s/files/1/0792/7614/7003/files/manual-kuba-mali2.pdf?v=1768240454), and [support](https://kuba.audio/pages/suporte) for retail features and gestures.
- [JieLi Android Bluetooth SDK](https://github.com/Jieli-Tech/Android-JL_Bluetooth), [Bluetooth SIG A2DP](https://www.bluetooth.com/wp-content/uploads/Files/Specification/HTML/a2dp_v1-4-1_1752513648/A2DP_v1.4.1/out/en/index-en.html), and [Wireshark AVDTP fields](https://www.wireshark.org/docs/dfref/b/btavdtp.html) for protocol references.
- [Windows media sessions](https://learn.microsoft.com/uwp/api/windows.media.control.globalsystemmediatransportcontrolssessionmanager), [Android A2DP](https://developer.android.com/reference/android/bluetooth/BluetoothA2dp), [notification permission](https://developer.android.com/develop/ui/views/notifications/notification-permission), [media sessions](https://developer.android.com/reference/android/media/session/MediaSessionManager), and [Play Protect developer guidance](https://developers.google.com/android/play-protect/warning-dev-guidance).
- [Historical records](../Legado/README-INDICE.md) and the maintainer's Windows and Android bench tests. Raw captures remain on the test workstation.
