package java.awt.event;

import java.util.EventListener;

/** Receives WindowEvents. */
public interface WindowFocusListener extends EventListener {
    void windowGainedFocus(WindowEvent e);
    void windowLostFocus(WindowEvent e);
}
