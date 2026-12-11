# Kuba Mali 2 Game Mode

[Ler em português](MODO-JOGO.md)

The manual says to hold the left earbud's touch sensor for three seconds. The app has no Game Mode button because testing has yet to validate an equivalent Bluetooth command.

## Reviewing captures

Windows captures were compared before and after the gesture with audio playing continuously. The connection event identified the test unit's HCI handle. We examined ACL traffic, L2CAP channels, and AVDTP signaling in those sessions and found no `btavdtp.delay` field in the capture examined. Another session began with audio already connected and showed RTP traffic without the initial negotiation. The unit's acoustic delay remains unmeasured.

The [offline inspection script](ferramentas/inspecionar_avdtp.py) reads AVDTP signaling from PCAPNG or BTSnoop captures already associated with the unit. It requires Python 3 and TShark on your PATH. If the capture includes several devices, use the HCI handle observed for the unit in that session.

```powershell
python Documentacao/ferramentas/inspecionar_avdtp.py capture.pcapng --handle 0x40
```

The output includes frame number and relative timestamp, signal code, message type, codec, and delay when present. The script reads a local file and sends no commands to the earbuds.

## Measuring acoustic latency

1. Use a single host and keep the stereo output and volume fixed. Fix the earbud in place near the microphone.
2. Keep audio playing and record a sound pulse together with a visual marker from the same source. Capture both with the same recording clock.
3. Run three rounds with Game Mode off, on, then off. Toggle it on the earbud and record its audible confirmation.
4. Compare at least ten measurements per mode. Measure continuous playback separately from the delay before the first sound after silence.

AVDTP delay, when present, is a value reported by the receiver. The microphone experiment measures the full test path. [Official manual](https://cdn.shopify.com/s/files/1/0792/7614/7003/files/manual-kuba-mali2.pdf?v=1768240454) · [Wireshark AVDTP fields](https://www.wireshark.org/docs/dfref/b/btavdtp.html) · [A2DP specification](https://www.bluetooth.com/wp-content/uploads/Files/Specification/HTML/a2dp_v1-4-1_1752513648/A2DP_v1.4.1/out/en/index-en.html)
