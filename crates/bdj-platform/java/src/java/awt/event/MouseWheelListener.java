package java.awt.event;

import java.util.EventListener;

/** Receives MouseWheelEvents. */
public interface MouseWheelListener extends EventListener {
    void mouseWheelMoved(MouseWheelEvent e);
}
