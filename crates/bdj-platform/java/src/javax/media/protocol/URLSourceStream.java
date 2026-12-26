package javax.media.protocol;

import java.io.IOException;
import java.io.InputStream;
import java.net.URLConnection;

final class URLSourceStream implements PullSourceStream {
    private final URLConnection connection;
    private final InputStream in;
    private final ContentDescriptor type;
    private boolean ended;

    URLSourceStream(URLConnection connection, ContentDescriptor type) throws IOException {
        this.connection = connection;
        this.in = connection.getInputStream();
        this.type = type;
    }

    public ContentDescriptor getContentDescriptor() {
        return type;
    }

    public long getContentLength() {
        return connection.getContentLength();
    }

    public boolean endOfStream() {
        return ended;
    }

    public boolean willReadBlock() {
        try {
            return ended || in.available() == 0;
        } catch (IOException e) {
            return true;
        }
    }

    public int read(byte[] buffer, int offset, int length) throws IOException {
        int n = in.read(buffer, offset, length);
        ended |= n < 0;
        return n;
    }

    void close() throws IOException {
        in.close();
    }

    public Object[] getControls() {
        return new Object[0];
    }

    public Object getControl(String type) {
        return null;
    }
}
