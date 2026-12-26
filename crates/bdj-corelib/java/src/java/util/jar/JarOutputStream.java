package java.util.jar;

import java.io.IOException;
import java.io.OutputStream;
import java.util.zip.ZipEntry;
import java.util.zip.ZipOutputStream;

public class JarOutputStream extends ZipOutputStream {
    /** An extra field without content that marks the archive as a jar. */
    private static final byte[] MARK = {(byte) 0xfe, (byte) 0xca, 0, 0};

    private boolean started;

    public JarOutputStream(OutputStream out) throws IOException {
        super(out);
    }

    public JarOutputStream(OutputStream out, Manifest manifest) throws IOException {
        super(out);
        putNextEntry(new ZipEntry(JarFile.MANIFEST_NAME));
        manifest.write(this);
        closeEntry();
    }

    public void putNextEntry(ZipEntry e) throws IOException {
        if (!started) {
            started = true;
            byte[] extra = e.getExtra() == null ? new byte[0] : e.getExtra();
            byte[] marked = new byte[MARK.length + extra.length];
            System.arraycopy(MARK, 0, marked, 0, MARK.length);
            System.arraycopy(extra, 0, marked, MARK.length, extra.length);
            e.setExtra(marked);
        }
        super.putNextEntry(e);
    }
}
