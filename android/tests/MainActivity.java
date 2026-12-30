package app.boli;

import java.io.IOException;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.file.Files;
import java.nio.file.Path;

/** Host-side smoke test for the exact JNI signature used by Android. */
public final class MainActivity {
    static {
        System.loadLibrary("boli");
    }

    private static native String nativeTranscribe(
            String model, String vad, String language, short[] pcm, int size) throws IOException;

    public static void main(String[] args) throws IOException {
        if (args.length != 5) {
            throw new IllegalArgumentException("Expected model, VAD, language, raw PCM16, and a phrase");
        }
        ByteBuffer bytes = ByteBuffer.wrap(Files.readAllBytes(Path.of(args[3])))
                .order(ByteOrder.LITTLE_ENDIAN);
        short[] pcm = new short[bytes.remaining() / Short.BYTES];
        bytes.asShortBuffer().get(pcm);
        String text = nativeTranscribe(args[0], args[1], args[2], pcm, pcm.length);
        if (!text.contains(args[4])) {
            throw new AssertionError("Expected phrase missing from transcript: " + text);
        }
        System.out.println("JNI transcribed expected phrase: " + args[4]);
        try {
            nativeTranscribe(args[0], args[1], args[2], pcm, pcm.length + 1);
            throw new AssertionError("JNI accepted an out-of-bounds sample count");
        } catch (IOException expected) {
            System.out.println("JNI rejected an out-of-bounds sample count");
        }
    }
}
