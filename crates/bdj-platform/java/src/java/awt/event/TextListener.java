package java.awt.event;

import java.util.EventListener;

/** Receives TextEvents. */
public interface TextListener extends EventListener {
    void textValueChanged(TextEvent e);
}
