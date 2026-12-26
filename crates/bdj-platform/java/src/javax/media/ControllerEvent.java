package javax.media;

import java.util.EventObject;

public class ControllerEvent extends EventObject implements MediaEvent {
    protected final Controller source;

    public ControllerEvent(Controller source) {
        super(source);
        this.source = source;
    }

    public Controller getSourceController() {
        return source;
    }

    public Object getSource() {
        return source;
    }

    public String toString() {
        return getClass().getName() + "[source=" + getSource() + "]";
    }
}
