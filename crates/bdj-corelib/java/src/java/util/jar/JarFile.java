package java.util.jar;

import java.io.File;
import java.io.IOException;
import java.io.InputStream;
import java.util.zip.ZipEntry;
import java.util.zip.ZipFile;

/** Opening a jar does not verify its signature, whatever {@code verify} says. */
public class JarFile extends ZipFile {
    public static final String MANIFEST_NAME = "META-INF/MANIFEST.MF";

    private Manifest manifest;

    public JarFile(String name) throws IOException {
        super(name);
    }

    public JarFile(String name, boolean verify) throws IOException {
        super(name);
    }

    public JarFile(File file) throws IOException {
        super(file);
    }

    public JarFile(File file, boolean verify) throws IOException {
        super(file);
    }

    public JarFile(File file, boolean verify, int mode) throws IOException {
        super(file, mode);
    }

    public synchronized Manifest getManifest() throws IOException {
        if (manifest == null) {
            ZipEntry e = super.getEntry(MANIFEST_NAME);
            if (e != null) {
                InputStream in = super.getInputStream(e);
                manifest = new Manifest(in);
                in.close();
            }
        }
        return manifest;
    }

    public ZipEntry getEntry(String name) {
        JarEntry e = (JarEntry) super.getEntry(name);
        if (e != null) {
            try {
                Manifest m = getManifest();
                e.attributes = m == null ? null : m.getAttributes(e.getName());
            } catch (IOException broken) {
                e.attributes = null;
            }
        }
        return e;
    }

    protected ZipEntry newEntry(String name) {
        return new JarEntry(name);
    }

    public JarEntry getJarEntry(String name) {
        return (JarEntry) getEntry(name);
    }
}
