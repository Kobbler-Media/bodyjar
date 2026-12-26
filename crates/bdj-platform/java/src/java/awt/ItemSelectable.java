package java.awt;

import java.awt.event.ItemListener;

/** Something with items of which none or more are selected. */
public interface ItemSelectable {
    Object[] getSelectedObjects();

    void addItemListener(ItemListener l);

    void removeItemListener(ItemListener l);
}
