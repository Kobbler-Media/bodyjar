package org.bluray.media;

import java.util.EventObject;

public class PanningChangeEvent extends EventObject {
    private final float balance;
    private final float fade;

    public PanningChangeEvent(PanningControl source, float balance, float fade) {
        super(source);
        this.balance = balance;
        this.fade = fade;
    }

    public float getLeftRight() {
        return balance;
    }

    public float getFrontRear() {
        return fade;
    }
}
