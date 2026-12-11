package com.mali2.inspector;

import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.util.HexFormat;

public final class AncIdentityTest {
    private static byte[] hex(String text) { return HexFormat.of().parseHex(text); }

    public static void main(String[] args) throws Exception {
        verifyModeAndGain();
        equalProfileOnlyReadsGains();
        byte[] both = hex("AA55020008000456322E312E31002241AA55030002003907C768");
        ByteArrayOutputStream sent = new ByteArrayOutputStream();
        AncIdentity result = AncIdentity.read(new ByteArrayInputStream(both), sent);
        if (!"V2.1.1".equals(result.protocol) || result.chipCode != 7 || !"JL710N".equals(result.family())) {
            throw new AssertionError("Identidade decodificada incorretamente");
        }
        if (!HexFormat.of().withUpperCase().formatHex(sent.toByteArray()).equals("AA550200010004E336AA5503000100394C7B")) {
            throw new AssertionError("Consultas diferentes da captura Windows");
        }
        both[15] ^= 1;
        sent.reset();
        try {
            AncIdentity.read(new ByteArrayInputStream(both), sent);
            throw new AssertionError("CRC corrompido aceito");
        } catch (IOException expected) {
            if (sent.size() != 9) throw new AssertionError("Identificacao continuou apos falha");
        }
    }

    private static void verifyModeAndGain() throws Exception {
        byte[] baseline = hex("AA55020008000456322E312E31002241AA55030002003907C768");
        ByteArrayOutputStream input = new ByteArrayOutputStream();
        input.write(baseline);
        input.write(reply(4, new byte[]{0x15}));
        input.write(reply(5, new byte[]{0x2A, 0, 0, 0, 0x3F}));
        ByteArrayOutputStream sent = new ByteArrayOutputStream();
        AncIdentity.Session session = AncIdentity.connect(new ByteArrayInputStream(input.toByteArray()), sent);
        session.setMode(AncIdentity.Mode.TRANSPARENCIA);
        if (session.readGain(AncIdentity.Gain.FF_LEFT) != 0.5f) {
            throw new AssertionError("Ganho little-endian incorreto");
        }
        if (!HexFormat.of().withUpperCase().formatHex(sent.toByteArray()).contains("AA55050005002A14000000")) {
            throw new AssertionError("Consulta de ganho sem o ID definido");
        }
    }

    private static void equalProfileOnlyReadsGains() throws Exception {
        ByteArrayOutputStream input = new ByteArrayOutputStream();
        input.write(hex("AA55020008000456322E312E31002241AA55030002003907C768"));
        for (int seq = 4; seq < 8; seq++) input.write(reply(seq, new byte[]{0x2A, 0, 0, 0, 0x3F}));
        ByteArrayOutputStream sent = new ByteArrayOutputStream();
        AncIdentity.Session session = AncIdentity.connect(new ByteArrayInputStream(input.toByteArray()), sent);
        int half = Float.floatToIntBits(0.5f);
        session.applyProfileGains(new int[]{half, half, half, half});
        if (sent.size() != 18 + 4 * 13) throw new AssertionError("O perfil igual provocou escrita");
        try {
            session.applyProfileGains(new int[]{half, half, Float.floatToIntBits(1.5f), half});
            throw new AssertionError("Perfil acima do limite aceito");
        } catch (IOException expected) {
            if (sent.size() != 18 + 4 * 13) throw new AssertionError("Perfil inválido enviou comandos");
        }
    }

    private static byte[] reply(int seq, byte[] payload) throws IOException {
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        out.write(new byte[]{(byte) 0xAA, 0x55, (byte) seq, 0, (byte) payload.length, 0});
        out.write(payload);
        int crc = 0;
        for (byte value : out.toByteArray()) {
            crc ^= (value & 255) << 8;
            for (int i = 0; i != 8; i++) crc = ((crc << 1) ^ ((crc & 0x8000) == 0 ? 0 : 0x1021)) & 0xFFFF;
        }
        out.write(crc & 255);
        out.write(crc >>> 8);
        return out.toByteArray();
    }
}
