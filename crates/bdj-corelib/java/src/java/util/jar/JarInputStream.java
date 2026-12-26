package java.util.jar;

import java.io.IOException;
import java.io.InputStream;
import java.util.zip.ZipEntry;
import java.util.zip.ZipInputStream;

/** Reading a jar does not verify its signature, whatever {@code verify} says. */
public class JarInputStream extends ZipInputStream {
    private Manifest manifest;
    /** The first entry that is not the manifest or its directory, read ahead of the caller. */
    private JarEntry first;

    public JarInputStream(InputStream in) throws IOException {
        this(in, true);
    }

    public JarInputStream(InputStream in, boolean verify) throws IOException {
        super(in);
        JarEntry e = (JarEntry) super.getNextEntry();
        if (e != null && e.getName().equalsIgnoreCase("META-INF/")) {
            e = (JarEntry) super.getNextEntry();
        }
        if (e != null && e.getName().equalsIgnoreCase(JarFile.MANIFEST_NAME)) {
            manifest = new Manifest(this);
            closeEntry();
            e = (JarEntry) super.getNextEntry();
        }
        first = e;
    }

    public Manifest getManifest() {
        return manifest;
    }

    public ZipEntry getNextEntry() throws IOException {
        JarEntry next = first;
        first = null;
        if (next == null) {
            next = (JarEntry) super.getNextEntry();
        }
        if (next != null && manifest != null) {
            next.attributes = manifest.getAttributes(next.getName());
        }
        return next;
    }

    public JarEntry getNextJarEntry() throws IOException {
        return (JarEntry) getNextEntry();
    }

    public int read(byte[] b, int off, int len) throws IOException {
        return first == null ? super.read(b, off, len) : -1;
    }

    protected ZipEntry createZipEntry(String name) {
        return new JarEntry(name);
    }
}
