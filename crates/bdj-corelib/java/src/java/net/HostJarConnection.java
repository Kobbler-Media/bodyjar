package java.net;

import java.io.File;
import java.io.FileNotFoundException;
import java.io.IOException;
import java.io.InputStream;
import java.util.jar.JarFile;
import java.util.zip.ZipEntry;

/**
 * Reads an entry through the machine's filesystem, whose paths lead into jars the way jar: URLs do, or from the jar
 * itself where they do not.
 */
final class HostJarConnection extends JarURLConnection {
    private final URLConnection entry;
    private JarFile jar;
    /** The entry, if the filesystem does not have it. */
    private ZipEntry inside;

    HostJarConnection(URL url) throws IOException {
        super(url);
        if (!HostHandler.isLocalFile(getJarFileURL())) {
            throw Offline.refuse(getJarFileURL().getHost());
        }
        jarFileURLConnection = getJarFileURL().openConnection();
        entry = new FileURLConnection(url, new URL(url.getPath()).getPath());
    }

    public void connect() throws IOException {
        if (connected) {
            return;
        }
        try {
            entry.connect();
        } catch (FileNotFoundException e) {
            if (!new File(jarPath()).isFile()) {
                throw e;
            }
            if (getEntryName() != null) {
                inside = openJar().getEntry(getEntryName());
                if (inside == null) {
                    throw e;
                }
            }
        }
        connected = true;
    }

    private String jarPath() {
        String path = getJarFileURL().getPath();
        return new File(path).exists() ? path : UriText.decode(path);
    }

    private JarFile openJar() throws IOException {
        if (jar == null) {
            jar = new JarFile(jarPath());
        }
        return jar;
    }

    public JarFile getJarFile() throws IOException {
        connect();
        return openJar();
    }

    public InputStream getInputStream() throws IOException {
        connect();
        return inside == null ? entry.getInputStream() : openJar().getInputStream(inside);
    }

    public String getHeaderField(String name) {
        try {
            connect();
        } catch (IOException e) {
            return entry.getHeaderField(name);
        }
        if (inside != null && "content-length".equalsIgnoreCase(name)) {
            return String.valueOf(inside.getSize());
        }
        return entry.getHeaderField(name);
    }

    public String getHeaderField(int n) {
        return entry.getHeaderField(n);
    }

    public String getHeaderFieldKey(int n) {
        return entry.getHeaderFieldKey(n);
    }

    public long getLastModified() {
        return entry.getLastModified();
    }
}
