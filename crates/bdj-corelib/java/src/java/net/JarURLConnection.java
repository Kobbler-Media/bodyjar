package java.net;

import java.io.IOException;
import java.security.cert.Certificate;
import java.util.jar.Attributes;
import java.util.jar.JarEntry;
import java.util.jar.JarFile;
import java.util.jar.Manifest;

/** A connection to {@code jar:<url>!/[entry]}. */
public abstract class JarURLConnection extends URLConnection {
    protected URLConnection jarFileURLConnection;
    private final URL jarFileURL;
    private final String entryName;

    protected JarURLConnection(URL url) throws MalformedURLException {
        super(url);
        String file = url.getFile();
        int bang = file.lastIndexOf("!/");
        if (bang < 0) {
            throw new MalformedURLException("no !/ found in url spec:" + file);
        }
        jarFileURL = new URL(file.substring(0, bang));
        entryName = bang + 2 == file.length() ? null : UriText.decode(file.substring(bang + 2));
    }

    public URL getJarFileURL() {
        return jarFileURL;
    }

    public String getEntryName() {
        return entryName;
    }

    public abstract JarFile getJarFile() throws IOException;

    public JarEntry getJarEntry() throws IOException {
        connect();
        return entryName == null ? null : getJarFile().getJarEntry(entryName);
    }

    public Manifest getManifest() throws IOException {
        return getJarFile().getManifest();
    }

    public Attributes getAttributes() throws IOException {
        JarEntry entry = getJarEntry();
        return entry == null ? null : entry.getAttributes();
    }

    public Attributes getMainAttributes() throws IOException {
        Manifest manifest = getManifest();
        return manifest == null ? null : manifest.getMainAttributes();
    }

    /** Signatures inside a jar are not read. */
    public Certificate[] getCertificates() throws IOException {
        return null;
    }
}
