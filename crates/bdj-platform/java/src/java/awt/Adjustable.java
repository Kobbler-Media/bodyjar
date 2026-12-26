package java.awt;

import java.awt.event.AdjustmentListener;

/** Something with a number a user can change between bounds. */
public interface Adjustable {
    int HORIZONTAL = 0;
    int VERTICAL = 1;
    int NO_ORIENTATION = 2;

    int getOrientation();

    void setMinimum(int min);

    int getMinimum();

    void setMaximum(int max);

    int getMaximum();

    void setUnitIncrement(int increment);

    int getUnitIncrement();

    void setBlockIncrement(int increment);

    int getBlockIncrement();

    void setVisibleAmount(int amount);

    int getVisibleAmount();

    void setValue(int value);

    int getValue();

    void addAdjustmentListener(AdjustmentListener l);

    void removeAdjustmentListener(AdjustmentListener l);
}
