package java.net;

import java.io.ByteArrayInputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.util.Arrays;

/** A file or directory listing read through the machine's filesystem. */
final class FileURLConnection extends URLConnection {
    private final File file;
    private Headers headers;
    private InputStream in;

    FileURLConnection(URL url, String path) {
        super(url);
        file = locate(path);
    }

    /** The path as written wins over its %-decoded form: resource URLs are not encoded. */
    private static File locate(String path) {
        File raw = new File(path);
        return path.indexOf('%') < 0 || raw.exists() ? raw : new File(UriText.decode(path));
    }

    public void connect() throws IOException {
        if (connected) {
            return;
        }
        in = file.isDirectory() ? listing() : new FileInputStream(file);
        connected = true;
    }

    private InputStream listing() {
        String[] names = file.list();
        Arrays.sort(names);
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < names.length; i++) {
            out.append(names[i]).append('\n');
        }
        return new ByteArrayInputStream(out.toString().getBytes());
    }

    public InputStream getInputStream() throws IOException {
        connect();
        return in;
    }

    private Headers headers() {
        if (headers == null) {
            headers = new Headers();
            if (file.isDirectory()) {
                headers.add("content-type", "text/plain");
            } else {
                String type = guessContentTypeFromName(file.getName());
                headers.add("content-type", type == null ? "content/unknown" : type);
                headers.add("content-length", String.valueOf(file.length()));
            }
        }
        return headers;
    }

    public String getHeaderField(String name) {
        return headers().get(name);
    }

    public String getHeaderField(int n) {
        return headers().value(n);
    }

    public String getHeaderFieldKey(int n) {
        return headers().name(n);
    }

    public long getLastModified() {
        return file.lastModified();
    }
}
