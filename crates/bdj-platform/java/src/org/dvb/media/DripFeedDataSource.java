package org.dvb.media;

import java.io.IOException;
import javax.media.MediaLocator;
import javax.media.Time;
import javax.media.protocol.DataSource;

/** Drip feeding needs a decoder for loose MPEG pictures, which the player lacks: connecting fails. */
public class DripFeedDataSource extends DataSource {
    public DripFeedDataSource() {
    }

    public DripFeedDataSource(MediaLocator source) {
        setLocator(source);
    }

    public void setLocator(MediaLocator source) {
        if (source != null && "dripfeed://".equalsIgnoreCase(source.toExternalForm())) super.setLocator(source);
    }

    public void feed(byte[] clip_part) {
        throw new IllegalStateException("the drip feed is not connected");
    }

    public String getContentType() {
        return "video/dvb.mpeg.drip";
    }

    public void connect() throws IOException {
        throw new IOException("drip feeding is not supported");
    }

    public void disconnect() {
    }

    public void start() throws IOException {
        throw new IOException("the drip feed is not connected");
    }

    public void stop() throws IOException {
    }

    public Time getDuration() {
        return DURATION_UNKNOWN;
    }

    public Object[] getControls() {
        return new Object[0];
    }

    public Object getControl(String controlType) {
        return null;
    }
}
