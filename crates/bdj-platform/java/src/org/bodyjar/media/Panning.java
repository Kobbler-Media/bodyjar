package org.bodyjar.media;

import org.bluray.media.PanningChangeEvent;
import org.bluray.media.PanningChangeListener;
import org.bluray.media.PanningControl;

/** The balance the application asked for; nothing applies it. */
final class Panning extends PlayerControl implements PanningControl {
    private final Listeners listeners = new Listeners();
    private float balance;
    private float fade;

    public synchronized float getLeftRight() {
        return balance;
    }

    public synchronized float getFrontRear() {
        return fade;
    }

    public void setLeftRight(float balance) {
        setPosition(balance, getFrontRear());
    }

    public void setFrontRear(float fade) {
        setPosition(getLeftRight(), fade);
    }

    public synchronized void setPosition(float balance, float fade) {
        this.balance = Math.max(-1, Math.min(1, balance));
        this.fade = Math.max(-1, Math.min(1, fade));
        listeners.post(new PanningChangeEvent(this, this.balance, this.fade));
    }

    public void addPanningChangeListener(PanningChangeListener listener) {
        listeners.add(listener);
    }

    public void removePanningChangeListener(PanningChangeListener listener) {
        listeners.remove(listener);
    }
}
