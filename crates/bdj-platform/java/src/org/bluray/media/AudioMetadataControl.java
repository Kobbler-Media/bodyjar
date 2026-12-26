package org.bluray.media;

import javax.media.Control;

public interface AudioMetadataControl extends Control {
    boolean isMetaDataProcessingOn();

    void setMetaDataProcessingOn(boolean value);
}
