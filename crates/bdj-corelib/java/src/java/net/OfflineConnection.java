package java.net;

import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;

/** An http or https connection, which cannot be made. */
final class OfflineConnection extends HttpURLConnection {
    OfflineConnection(URL url) {
        super(url);
    }

    public void connect() throws IOException {
        throw Offline.refuse(url.getHost());
    }

    public InputStream getInputStream() throws IOException {
        if (!doInput) {
            throw new ProtocolException("Cannot read from URLConnection if doInput=false (call setDoInput(true))");
        }
        throw Offline.refuse(url.getHost());
    }

    public OutputStream getOutputStream() throws IOException {
        if (!doOutput) {
            throw new ProtocolException("cannot write to a URLConnection if doOutput=false - call setDoOutput(true)");
        }
        throw Offline.refuse(url.getHost());
    }

    public void disconnect() {}

    public boolean usingProxy() {
        return false;
    }
}
