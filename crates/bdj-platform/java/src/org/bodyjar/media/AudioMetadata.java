package org.bodyjar.media;

import org.bluray.media.AudioMetadataControl;

/** The switch for metadata in the audio; nothing reads it. */
final class AudioMetadata extends PlayerControl implements AudioMetadataControl {
    private volatile boolean on;

    public boolean isMetaDataProcessingOn() {
        return on;
    }

    public void setMetaDataProcessingOn(boolean on) {
        this.on = on;
    }
}
