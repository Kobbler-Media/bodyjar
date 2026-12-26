package javax.media;

import java.awt.Component;

public interface Player extends MediaHandler, Controller, Duration {
    Component getVisualComponent();

    GainControl getGainControl();

    Component getControlPanelComponent();

    void start();

    void addController(Controller controller) throws IncompatibleTimeBaseException;

    void removeController(Controller controller);
}
