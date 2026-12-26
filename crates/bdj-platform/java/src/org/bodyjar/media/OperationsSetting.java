package org.bodyjar.media;

import org.bluray.media.UOMaskTableChangedEvent;
import org.bluray.media.UOMaskTableControl;
import org.bluray.media.UOMaskTableListener;
import org.bluray.media.UOMaskedEvent;

/** Which user operations the disc forbids just now. */
final class OperationsSetting extends PlayerControl implements UOMaskTableControl {
    private static final int OPERATIONS = 64;

    private final Listeners listeners = new Listeners();

    public boolean[] getMaskedUOTable() {
        long mask = Transport.maskedOperations();
        boolean[] table = new boolean[OPERATIONS];
        for (int i = 0; i < OPERATIONS; i++) table[i] = (mask >>> i & 1) != 0;
        return table;
    }

    public void addUOMaskTableEventListener(UOMaskTableListener listener) {
        listeners.add(listener);
    }

    public void removeUOMaskTableEventListener(UOMaskTableListener listener) {
        listeners.remove(listener);
    }

    void changed() {
        listeners.post(new UOMaskTableChangedEvent(this));
    }

    void refused(int operation) {
        listeners.post(new UOMaskedEvent(this, operation));
    }
}
