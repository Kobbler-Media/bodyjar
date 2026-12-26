package java.awt.event;

import java.util.EventListener;

/** Receives WindowEvents. */
public interface WindowStateListener extends EventListener {
    void windowStateChanged(WindowEvent e);
}
