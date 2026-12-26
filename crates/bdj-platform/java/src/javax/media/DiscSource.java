package javax.media;

import java.io.IOException;
import javax.media.protocol.DataSource;

/** A playlist or sound on the disc; the player reads it itself. */
final class DiscSource extends DataSource {
    DiscSource(MediaLocator locator) {
        super(locator);
    }

    public String getContentType() {
        return "bd";
    }

    public void connect() {
    }

    public void disconnect() {
    }

    public void start() {
    }

    public void stop() {
    }

    public Time getDuration() {
        return DURATION_UNKNOWN;
    }

    public Object[] getControls() {
        return new Object[0];
    }

    public Object getControl(String type) {
        return null;
    }
}
