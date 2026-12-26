package javax.media.protocol;

import java.io.IOException;
import java.net.URL;
import java.net.URLConnection;
import javax.media.MediaLocator;
import javax.media.Time;

public class URLDataSource extends PullDataSource {
    protected URLConnection conn;
    protected ContentDescriptor contentType;
    protected boolean connected;
    private URLSourceStream stream;

    protected URLDataSource() {
    }

    public URLDataSource(URL url) throws IOException {
        super();
        setLocator(new MediaLocator(url));
    }

    private void requireConnection() {
        if (!connected) throw new Error("the data source is not connected");
    }

    public PullSourceStream[] getStreams() {
        requireConnection();
        return new PullSourceStream[] {stream};
    }

    public void connect() throws IOException {
        initCheck();
        conn = getLocator().getURL().openConnection();
        conn.connect();
        String type = conn.getContentType();
        contentType = new ContentDescriptor(ContentDescriptor.mimeTypeToPackageName(
            type == null ? ContentDescriptor.CONTENT_UNKNOWN : type));
        stream = new URLSourceStream(conn, contentType);
        connected = true;
    }

    public String getContentType() {
        requireConnection();
        return contentType.getContentType();
    }

    public void disconnect() {
        if (!connected) return;
        connected = false;
        try {
            stream.close();
        } catch (IOException e) {
            // Nothing is read from it any more.
        }
    }

    public void start() throws IOException {
    }

    public void stop() throws IOException {
    }

    public Time getDuration() {
        return DURATION_UNKNOWN;
    }

    public Object[] getControls() {
        return new Object[0];
    }

    public Object getControl(String controlName) {
        return null;
    }
}
