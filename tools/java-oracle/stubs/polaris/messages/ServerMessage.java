package polaris.messages;

import java.io.ByteArrayOutputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import java.io.UncheckedIOException;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import polaris.messages.outgoing.MessageComposer;

/**
 * Stands in for the emulator's ServerMessage, which writes through Netty. Both write through
 * {@link java.io.DataOutput}, whose contract fixes the bytes; Oracle.java, which checks the writer
 * itself, explains why that is enough.
 */
public final class ServerMessage {
    private final ByteArrayOutputStream bytes = new ByteArrayOutputStream();
    private final DataOutputStream out = new DataOutputStream(this.bytes);
    private MessageComposer composer;

    private interface Write {
        void run() throws IOException;
    }

    private static void write(Write write) {
        try {
            write.run();
        } catch (IOException e) {
            throw new UncheckedIOException(e);
        }
    }

    public ServerMessage init(int header) {
        write(() -> {
            this.out.writeInt(0);
            this.out.writeShort(header);
        });
        return this;
    }

    public void appendInt(Integer value) {
        write(() -> this.out.writeInt(value));
    }

    /** As the emulator's: two shorts, the first of them zero. */
    public void appendInt(Short value) {
        this.appendShort(0);
        this.appendShort(value);
    }

    public void appendShort(int value) {
        write(() -> this.out.writeShort(value));
    }

    public void appendBoolean(Boolean value) {
        write(() -> this.out.writeBoolean(value));
    }

    public void appendString(String value) {
        byte[] data = value.getBytes(StandardCharsets.UTF_8);
        write(() -> {
            this.out.writeShort(data.length);
            this.out.write(data);
        });
    }

    public MessageComposer getComposer() {
        return this.composer;
    }

    public void setComposer(MessageComposer composer) {
        this.composer = composer;
    }

    /** The finished frame: the placeholder patched with the length of everything after it. */
    public byte[] frame() {
        byte[] frame = this.bytes.toByteArray();
        ByteBuffer.wrap(frame).putInt(0, frame.length - 4);
        return frame;
    }
}
