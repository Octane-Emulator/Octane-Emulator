import java.io.ByteArrayOutputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.util.LinkedHashMap;
import java.util.Map;

/**
 * Prints the bytes the reference implementation puts on the wire for a set of packets, as
 * "name<TAB>hex" lines, so the Rust writer can be checked against them.
 *
 * <p>Why this is a valid oracle: the emulator builds packets through Netty's
 * {@code ByteBufOutputStream}, and both it and {@link DataOutputStream} implement
 * {@link java.io.DataOutput}, whose contract fixes the byte layout of every primitive written here
 * (four-byte big-endian ints, two-byte big-endian shorts, one-byte booleans, IEEE 754 doubles).
 * The one place the two differ is NaN — {@code DataOutputStream} canonicalises it, Netty writes the
 * raw bits — so no NaN appears below. See the note on {@code PacketWriter::write_f64}.
 *
 * <p>Framing mirrors {@code ServerMessage}: a zero placeholder, the header, the body, then the
 * placeholder patched with {@code writerIndex - 4}, which is the header plus the body.
 *
 * <p>Run: {@code java tools/java-oracle/Oracle.java > crates/protocol/tests/golden/java-oracle.txt}
 */
public final class Oracle {

    /** One packet under construction, with the emulator's own append methods. */
    static final class Packet {
        private final ByteArrayOutputStream body = new ByteArrayOutputStream();
        private final DataOutputStream out = new DataOutputStream(body);
        private final int header;

        Packet(int header) {
            this.header = header;
        }

        Packet appendString(String value) throws IOException {
            byte[] data = value.getBytes(StandardCharsets.UTF_8);
            this.out.writeShort(data.length);
            this.out.write(data);
            return this;
        }

        Packet appendInt(int value) throws IOException {
            this.out.writeInt(value);
            return this;
        }

        Packet appendInt(boolean value) throws IOException {
            this.out.writeInt(value ? 1 : 0);
            return this;
        }

        Packet appendShort(int value) throws IOException {
            this.out.writeShort(value);
            return this;
        }

        Packet appendByte(int value) throws IOException {
            this.out.writeByte(value);
            return this;
        }

        Packet appendBoolean(boolean value) throws IOException {
            this.out.writeBoolean(value);
            return this;
        }

        Packet appendDouble(double value) throws IOException {
            this.out.writeDouble(value);
            return this;
        }

        Packet appendRawBytes(byte[] bytes) throws IOException {
            this.out.write(bytes);
            return this;
        }

        /** The framed packet: length, header, body. */
        byte[] frame() throws IOException {
            this.out.flush();
            byte[] payload = this.body.toByteArray();
            ByteArrayOutputStream framed = new ByteArrayOutputStream();
            DataOutputStream stream = new DataOutputStream(framed);
            stream.writeInt(2 + payload.length); // writerIndex - 4
            stream.writeShort(this.header);
            stream.write(payload);
            stream.flush();
            return framed.toByteArray();
        }
    }

    public static void main(String[] args) throws IOException {
        Map<String, Packet> cases = new LinkedHashMap<>();

        cases.put("empty", new Packet(9999));
        cases.put("int_and_string", new Packet(3005).appendInt(42).appendString("hello"));
        cases.put("empty_string", new Packet(1).appendString(""));
        cases.put("utf8_string", new Packet(1).appendString("è"));
        cases.put("utf8_mixed", new Packet(1).appendString("Città 東京 🏨"));
        cases.put(
                "every_field",
                new Packet(1)
                        .appendByte(0xAB)
                        .appendShort(-2)
                        .appendShort(65535)
                        .appendInt(-1)
                        .appendBoolean(true)
                        .appendBoolean(false)
                        .appendInt(true)
                        .appendDouble(1.0)
                        .appendRawBytes(new byte[] {(byte) 0xDE, (byte) 0xAD}));
        cases.put(
                "numeric_edges",
                new Packet(42)
                        .appendInt(Integer.MIN_VALUE)
                        .appendInt(Integer.MAX_VALUE)
                        .appendInt(0)
                        .appendShort(Short.MIN_VALUE)
                        .appendShort(Short.MAX_VALUE));
        cases.put(
                "doubles",
                new Packet(7)
                        .appendDouble(0.0)
                        .appendDouble(-0.0)
                        .appendDouble(0.1)
                        .appendDouble(-1.5)
                        .appendDouble(Double.MIN_VALUE)
                        .appendDouble(Double.MAX_VALUE)
                        .appendDouble(Double.POSITIVE_INFINITY)
                        .appendDouble(Double.NEGATIVE_INFINITY));
        cases.put("header_low", new Packet(11));
        cases.put("header_high", new Packet(10322));

        StringBuilder sb = new StringBuilder();
        sb.append("# Generated by tools/java-oracle/Oracle.java -- do not edit by hand.\n");
        sb.append("# Each line is a case name, a tab, and the framed packet as lowercase hex.\n");
        for (Map.Entry<String, Packet> entry : cases.entrySet()) {
            sb.append(entry.getKey()).append('\t').append(hex(entry.getValue().frame())).append('\n');
        }
        System.out.print(sb);
    }

    private static String hex(byte[] bytes) {
        StringBuilder sb = new StringBuilder(bytes.length * 2);
        for (byte b : bytes) {
            sb.append(String.format("%02x", b));
        }
        return sb.toString();
    }
}
