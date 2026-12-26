package org.bluray.media;

import javax.media.Control;

public interface AngleControl extends Control {
    int getCurrentAngle();

    int getAvailableAngles();

    void selectDefaultAngle();

    void selectAngle(int angle) throws InvalidAngleException;

    void addAngleChangeListener(AngleChangeListener listener);

    void removeAngleChangeListener(AngleChangeListener listener);
}
