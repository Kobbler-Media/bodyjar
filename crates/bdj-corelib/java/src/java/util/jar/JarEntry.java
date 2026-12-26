package java.util.jar;

import java.io.IOException;
import java.security.cert.Certificate;
import java.util.zip.ZipEntry;

public class JarEntry extends ZipEntry {
    Attributes attributes;

    public JarEntry(String name) {
        super(name);
    }

    public JarEntry(ZipEntry e) {
        super(e);
    }

    public JarEntry(JarEntry e) {
        super(e);
        attributes = e.attributes;
    }

    public Attributes getAttributes() throws IOException {
        return attributes;
    }

    /** Signatures are not read, so there are none. */
    public Certificate[] getCertificates() {
        return null;
    }
}
