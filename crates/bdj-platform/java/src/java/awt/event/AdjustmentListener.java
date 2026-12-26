package java.awt.event;

import java.util.EventListener;

/** Receives AdjustmentEvents. */
public interface AdjustmentListener extends EventListener {
    void adjustmentValueChanged(AdjustmentEvent e);
}
