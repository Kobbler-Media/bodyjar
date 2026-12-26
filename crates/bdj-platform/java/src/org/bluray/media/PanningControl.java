package org.bluray.media;

import javax.media.Control;

public interface PanningControl extends Control {
    void addPanningChangeListener(PanningChangeListener panningChangeListener);

    void removePanningChangeListener(PanningChangeListener panningChangeListener);

    float getLeftRight();

    float getFrontRear();

    void setLeftRight(float value);

    void setFrontRear(float value);

    void setPosition(float value, float value2);
}
