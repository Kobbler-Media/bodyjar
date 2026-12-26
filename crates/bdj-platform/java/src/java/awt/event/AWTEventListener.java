package java.awt.event;

import java.awt.AWTEvent;
import java.util.EventListener;

/** Watches every event an application's components receive. */
public interface AWTEventListener extends EventListener {
    void eventDispatched(AWTEvent event);
}
