package javax.media;

public class ControllerClosedEvent extends ControllerEvent {
    private final String reason;

    public ControllerClosedEvent(Controller source) {
        this(source, null);
    }

    public ControllerClosedEvent(Controller source, String reason) {
        super(source);
        this.reason = reason;
    }

    public String getMessage() {
        return reason;
    }

    public String toString() {
        return getClass().getName() + "[source=" + getSource() + ",reason=" + reason + "]";
    }
}
