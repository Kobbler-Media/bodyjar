package javax.media.protocol;

import java.io.IOException;
import javax.media.Duration;
import javax.media.MediaLocator;

public abstract class DataSource implements Controls, Duration {
    private MediaLocator locator;

    public DataSource() {
    }

    public DataSource(MediaLocator source) {
        locator = source;
    }

    public void setLocator(MediaLocator source) {
        locator = source;
    }

    public MediaLocator getLocator() {
        return locator;
    }

    protected void initCheck() {
        if (locator == null) throw new Error("the data source has no locator");
    }

    public abstract String getContentType();

    public abstract void connect() throws IOException;

    public abstract void disconnect();

    public abstract void start() throws IOException;

    public abstract void stop() throws IOException;
}
