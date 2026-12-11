package com.mali2.inspector;

import java.io.DataInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.charset.StandardCharsets;
import java.util.EnumMap;
import java.util.Locale;
import java.util.Map;

final class AncIdentity {
    final String protocol;
    final int chipCode;

    private AncIdentity(String protocol, int chipCode) {
        this.protocol = protocol;
        this.chipCode = chipCode;
    }

    String family() {
        return chipCode == 0x07 || chipCode == 0xA7 ? "JL710N" : "Família desconhecida";
    }

    enum Mode {
        NORMAL(0x13, "Normal"), ANC(0x14, "Cancelamento"), TRANSPARENCIA(0x15, "Transparência");
        final int command;
        final String label;

        Mode(int command, String label) {
            this.command = command;
            this.label = label;
        }
    }

    enum Gain {
        FF_LEFT(0x14, "FF esquerdo", Float.intBitsToFloat(0x3E00E9F9)),
        FB_LEFT(0x1F, "FB esquerdo", 1.0f),
        TRANS_LEFT(0x44, "Transparência esquerda", Float.intBitsToFloat(0x3F004DCE)),
        COMP_LEFT(0x57, "Compensação esquerda", 1.0f),
        FF_RIGHT(0x58, "FF direito", Float.intBitsToFloat(0x3E00E9F9)),
        FB_RIGHT(0x59, "FB direito", 1.0f),
        TRANS_RIGHT(0x5A, "Transparência direita", Float.intBitsToFloat(0x3F004DCE)),
        COMP_RIGHT(0x5B, "Compensação direita", 1.0f);

        final int id;
        final String label;
        final float original;

        Gain(int id, String label, float original) {
            this.id = id;
            this.label = label;
            this.original = original;
        }
    }

    static AncIdentity read(InputStream source, OutputStream output) throws IOException {
        return connect(source, output).identity;
    }

    static Session connect(InputStream source, OutputStream output) throws IOException {
        Session session = new Session(source, output);
        byte[] version = session.query(4, new byte[0]);
        if (version.length != 8 || version[7] != 0) {
            throw new IOException("Formato desconhecido na resposta de versão do protocolo ANC");
        }
        String protocol = new String(version, 1, 6, StandardCharsets.US_ASCII);
        if (!"V2.1.1".equals(protocol)) {
            throw new IOException("Protocolo ANC " + protocol + " sem compatibilidade verificada");
        }
        byte[] chip = session.query(0x39, new byte[0]);
        if (chip.length != 2) throw new IOException("Formato desconhecido na resposta da família");
        session.identity = new AncIdentity(protocol, chip[1] & 0xff);
        return session;
    }

    static final class Session {
        private final DataInputStream input;
        private final OutputStream output;
        private int sequence = 2;
        AncIdentity identity;

        private Session(InputStream source, OutputStream output) {
            this.input = new DataInputStream(source);
            this.output = output;
        }

        private void requireControlProfile() throws IOException {
            if (identity.chipCode != 0x07) {
                throw new IOException("A família retornada não tem controles ANC validados neste perfil");
            }
        }

        void setMode(Mode mode) throws IOException {
            requireControlProfile();
            if (query(mode.command, new byte[0]).length != 1) {
                throw new IOException("O fone não confirmou o modo");
            }
        }

        float readGain(Gain gain) throws IOException {
            requireControlProfile();
            byte[] data = query(0x2A, little(4).putInt(gain.id).array());
            if (data.length != 5) throw new IOException("Formato de ganho inválido");
            float value = ByteBuffer.wrap(data).order(ByteOrder.LITTLE_ENDIAN).getFloat(1);
            if (!Float.isFinite(value)) throw new IOException("Valor de ganho inválido");
            return value;
        }

        String readGains() throws IOException {
            StringBuilder result = new StringBuilder();
            for (Gain gain : Gain.values()) {
                if (result.length() > 0) result.append('\n');
                float value = readGain(gain);
                result.append(gain.label).append(": ");
                result.append(value > 0 ? String.format(Locale.ROOT, "%.2f dB", db(value))
                    : String.format(Locale.ROOT, "valor linear %.6f", value));
            }
            return result.toString();
        }

        String setPair(boolean transparency, double requested, boolean relative) throws IOException {
            requireControlProfile();
            double max = transparency ? 0 : 3;
            if (!Double.isFinite(requested) || (relative
                ? (requested != -1 && requested != 1) : (requested < -30 || requested > max))) {
                throw new IOException("Ganho fora da faixa permitida");
            }
            Gain left = transparency ? Gain.TRANS_LEFT : Gain.FF_LEFT;
            Gain right = transparency ? Gain.TRANS_RIGHT : Gain.FF_RIGHT;
            Map<Gain, Float> before = new EnumMap<>(Gain.class);
            before.put(left, readGain(left));
            before.put(right, readGain(right));
            double target = requested;
            if (relative) {
                double l = db(before.get(left));
                double r = db(before.get(right));
                if (!Double.isFinite(l) || !Double.isFinite(r) || Math.abs(l - r) > 0.01) {
                    throw new IOException("O par tem ganhos diferentes ou indisponíveis. Informe um valor em dB.");
                }
                target = Math.max(-30, Math.min(max, Math.round(l * 100) / 100.0 + requested));
            }
            float value = target == (transparency ? -6 : -18) ? left.original : (float) Math.pow(10, target / 20);
            Map<Gain, Float> targetValues = new EnumMap<>(Gain.class);
            targetValues.put(left, value);
            targetValues.put(right, value);
            writeVerified(before, targetValues);
            return String.format(Locale.ROOT, "%s: %.2f dB nos dois lados, conferidos por leitura.",
                transparency ? "Transparência" : "Cancelamento FF", db(value));
        }


        int[] setAbsoluteGains(Double anc, Double trans) throws IOException {
            requireControlProfile();
            Map<Gain, Float> target = new EnumMap<>(Gain.class);
            Map<Gain, Float> before = new EnumMap<>(Gain.class);
            if (anc != null) addAbsolutePair(target, anc, false);
            if (trans != null) addAbsolutePair(target, trans, true);
            for (Gain gain : target.keySet()) before.put(gain, readGain(gain));
            writeVerified(before, target);
            return readProfileGains();
        }

        private void addAbsolutePair(Map<Gain, Float> target, double db, boolean transparency) throws IOException {
            if (!Double.isFinite(db) || db < -30 || db > (transparency ? 0 : 3)) {
                throw new IOException("Ganho fora da faixa permitida");
            }
            Gain left = transparency ? Gain.TRANS_LEFT : Gain.FF_LEFT;
            Gain right = transparency ? Gain.TRANS_RIGHT : Gain.FF_RIGHT;
            float linear = db == (transparency ? -6 : -18) ? left.original : (float) Math.pow(10, db / 20);
            target.put(left, linear);
            target.put(right, linear);
        }

        int[] readProfileGains() throws IOException {
            return new int[]{
                Float.floatToIntBits(readGain(Gain.FF_LEFT)),
                Float.floatToIntBits(readGain(Gain.FF_RIGHT)),
                Float.floatToIntBits(readGain(Gain.TRANS_LEFT)),
                Float.floatToIntBits(readGain(Gain.TRANS_RIGHT))
            };
        }

        void applyProfileGains(int[] bits) throws IOException {
            requireControlProfile();
            if (bits.length != 4) throw new IOException("Perfil de ganhos incompleto");
            Gain[] controls = {Gain.FF_LEFT, Gain.FF_RIGHT, Gain.TRANS_LEFT, Gain.TRANS_RIGHT};
            Map<Gain, Float> target = new EnumMap<>(Gain.class);
            Map<Gain, Float> before = new EnumMap<>(Gain.class);
            for (int i = 0; i < controls.length; i++) {
                float value = Float.intBitsToFloat(bits[i]);
                float minimum = (float) Math.pow(10, -30.0 / 20);
                float maximum = i < 2 ? (float) Math.pow(10, 3.0 / 20) : 1.0f;
                if (!Float.isFinite(value) || value < minimum || value > maximum) {
                    throw new IOException("Perfil contém ganho fora da faixa");
                }
                target.put(controls[i], value);
            }
            for (Gain gain : target.keySet()) before.put(gain, readGain(gain));
            writeVerified(before, target);
        }


        void restoreGains() throws IOException {
            requireControlProfile();
            Map<Gain, Float> before = new EnumMap<>(Gain.class);
            Map<Gain, Float> target = new EnumMap<>(Gain.class);
            for (Gain gain : Gain.values()) {
                before.put(gain, readGain(gain));
                target.put(gain, gain.original);
            }
            writeVerified(before, target);
        }

        private void writeVerified(Map<Gain, Float> before, Map<Gain, Float> target) throws IOException {
            java.util.List<Gain> changed = new java.util.ArrayList<>();
            try {
                for (Map.Entry<Gain, Float> entry : target.entrySet()) {
                    Gain gain = entry.getKey();
                    float value = entry.getValue();
                    if (Float.floatToIntBits(value) == Float.floatToIntBits(before.get(gain))) continue;
                    changed.add(gain);
                    writeGain(gain, value);
                }
            } catch (IOException err) {
                boolean recovered = true;
                for (int i = changed.size() - 1; i >= 0; i--) {
                    Gain gain = changed.get(i);
                    try { writeGain(gain, before.get(gain)); }
                    catch (IOException restore) { recovered = false; err.addSuppressed(restore); }
                }
                throw new IOException(err.getMessage() + (recovered
                    ? " Valores anteriores conferidos." : " Recuperação parcial; releia os ganhos."), err);
            }
        }

        private void writeGain(Gain gain, float value) throws IOException {
            query(0x29, little(8).putInt(gain.id).putFloat(value).array());
            try { Thread.sleep(120); }
            catch (InterruptedException e) {
                Thread.currentThread().interrupt();
                throw new IOException("Conferência interrompida", e);
            }
            if (Float.floatToIntBits(readGain(gain)) != Float.floatToIntBits(value)) {
                throw new IOException("O fone devolveu outro valor para " + gain.label);
            }
        }

        String readFilterSize() throws IOException {
            requireControlProfile();
            byte[] data = query(0x30, new byte[0]);
            if (data.length != 5) throw new IOException("Formato de tamanho dos coeficientes inválido");
            long size = Integer.toUnsignedLong(ByteBuffer.wrap(data).order(ByteOrder.LITTLE_ENDIAN).getInt(1));
            return size + " bytes de coeficientes ANC informados pelo fone.";
        }

        private byte[] query(int command, byte[] params) throws IOException {
            int seq = sequence;
            sequence = sequence == 255 ? 1 : sequence + 1;
            ByteBuffer request = little(params.length + 9);
            request.put((byte) 0xAA).put((byte) 0x55).put((byte) seq).put((byte) 0);
            request.putShort((short) (1 + params.length)).put((byte) command).put(params);
            request.putShort((short) crc16(0, request.array(), request.position()));
            output.write(request.array());
            output.flush();

            byte[] header = new byte[6];
            input.readFully(header);
            if (u16(header, 0) != 0x55AA || (header[2] & 255) != seq) {
                throw new IOException("Cabeçalho ou sequência da resposta inválidos");
            }
            int length = u16(header, 4);
            if (length < 1 || length > 256) throw new IOException("Tamanho da resposta inválido");
            byte[] data = new byte[length];
            input.readFully(data);
            int receivedCrc = input.readUnsignedByte() | (input.readUnsignedByte() << 8);
            if (receivedCrc != crc16(crc16(0, header, header.length), data, data.length)) {
                throw new IOException("Checksum da resposta inválido");
            }
            if ((data[0] & 255) == 0xFE) {
                throw new IOException(data.length > 1
                    ? String.format(Locale.ROOT, "Fone recusou a ação (0x%02X)", data[1] & 255)
                    : "Fone recusou a ação");
            }
            if ((data[0] & 255) != command) throw new IOException("Tipo de resposta inesperado");
            return data;
        }
    }

    private static double db(float v) {
        return v > 0 ? 20.0 * Math.log10(v) : Double.NEGATIVE_INFINITY;
    }

    private static ByteBuffer little(int count) {
        return ByteBuffer.allocate(count).order(ByteOrder.LITTLE_ENDIAN);
    }

    private static int u16(byte[] bytes, int offset) {
        return (bytes[offset] & 0xff) | ((bytes[offset + 1] & 0xff) << 8);
    }

    private static int crc16(int crc, byte[] bytes, int length) {
        for (int i = 0; i < length; i++) {
            crc ^= (bytes[i] & 0xff) << 8;
            for (int bit = 0; bit < 8; bit++) {
                crc = ((crc << 1) ^ ((crc & 0x8000) == 0 ? 0 : 0x1021)) & 0xffff;
            }
        }
        return crc;
    }
}
