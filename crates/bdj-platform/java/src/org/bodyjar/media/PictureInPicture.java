package org.bodyjar.media;

import javax.media.Time;
import org.bluray.media.AsynchronousPiPControl;
import org.bluray.media.PiPStatusEvent;
import org.bluray.media.PiPStatusListener;

/** The secondary video; its stream and whether it shows are in a player register. */
final class PictureInPicture extends VideoSetting implements AsynchronousPiPControl {
    private static final int SHOWN = 0x80000000;
    private static final int NUMBER = 0xff00;

    private final Listeners listeners = new Listeners();
    private boolean fullScreen;

    PictureInPicture(DiscPlayer player) {
        super(player, "V2");
    }

    public int getCurrentStreamNumber() {
        return (Transport.register(Transport.SECONDARY) & NUMBER) >> 8;
    }

    void choose(int number) {
        Transport.setRegister(Transport.SECONDARY, number << 8, NUMBER);
    }

    public boolean getDisplay() {
        return (Transport.register(Transport.SECONDARY) & SHOWN) != 0;
    }

    public void setDisplay(boolean on) {
        Transport.setRegister(Transport.SECONDARY, on ? SHOWN : 0, SHOWN);
    }

    public boolean getFullScreen() {
        return fullScreen;
    }

    public void setFullScreen(boolean on) {
        fullScreen = on;
    }

    public boolean getIsSyncedDuringTrickPlay() {
        return false;
    }

    public void start() {
        setDisplay(true);
    }

    public void stop() {
        setDisplay(false);
    }

    public void pause() {
    }

    public boolean resume() {
        return getDisplay();
    }

    public Time getElapsedTime() {
        return player.getMediaTime();
    }

    public void addPiPStatusListener(PiPStatusListener listener) {
        listeners.add(listener);
    }

    public void removePiPStatusListener(PiPStatusListener listener) {
        listeners.remove(listener);
    }

    void changed(int register) {
        listeners.post(new PiPStatusEvent((register & SHOWN) != 0, this));
    }
}
