package java.net;

import java.io.IOException;
import java.io.InputStream;

/** Tells a stream's content type from its first bytes. */
final class StreamTypes {
    /** Leading bytes in Latin-1, each followed by its type. */
    private static final String[] MAGIC = {
        "GIF8", "image/gif", "#def", "image/x-bitmap", "! XPM2", "image/x-pixmap",
        "\u0089PNG\r\n\u001a\n", "image/png", "\u00ff\u00d8\u00ff\u00e0", "image/jpeg", "\u00ff\u00d8\u00ff\u00ee", "image/jpg",
        ".snd", "audio/basic", "RIFF", "audio/x-wav", "\u00ca\u00fe\u00ba\u00be", "application/java-vm",
        "\u00ac\u00ed", "application/x-java-serialized-object", "<!", "text/html", "<html", "text/html", "<body", "text/html",
        "<head", "text/html", "<HTML", "text/html", "<BODY", "text/html", "<HEAD", "text/html", "<?xml", "application/xml",
    };

    private StreamTypes() {}

    static String guess(InputStream in) throws IOException {
        if (!in.markSupported()) {
            return null;
        }
        in.mark(8);
        StringBuffer start = new StringBuffer();
        for (int c = in.read(); c >= 0 && start.length() < 8; c = start.length() < 8 ? in.read() : -1) {
            start.append((char) c);
        }
        in.reset();
        for (int i = 0; i < MAGIC.length; i += 2) {
            if (start.toString().startsWith(MAGIC[i])) {
                return MAGIC[i + 1];
            }
        }
        return null;
    }
}
