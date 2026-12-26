package org.bluray.media;

import org.dvb.media.VideoPresentationControl;

public interface PiPControl extends VideoPresentationControl {
    void addPiPStatusListener(PiPStatusListener piPStatusListener);

    void removePiPStatusListener(PiPStatusListener piPStatusListener);

    int getCurrentStreamNumber();

    void selectStreamNumber(int value) throws StreamNotAvailableException;

    void setDisplay(boolean value);

    boolean getDisplay();

    void setFullScreen(boolean value);

    boolean getFullScreen();

    boolean getIsSyncedDuringTrickPlay();
}
