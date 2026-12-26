package org.havi.ui;

import org.havi.ui.event.HActionListener;
import org.havi.ui.event.HFocusListener;

public class HTextButton extends HStaticText implements HNavigable {
    public HTextButton(String text, int x, int y, int width, int height) { super(text, x, y, width, height); }

    public void setActionCommand(String command) {}
    public void addHActionListener(HActionListener listener) {}
    public void addHFocusListener(HFocusListener listener) { addFocusListener(listener); }
    public void setFocusTraversal(HNavigable up, HNavigable down, HNavigable left, HNavigable right) {}
}
