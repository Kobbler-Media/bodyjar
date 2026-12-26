package javax.media;

public class ConnectionErrorEvent extends ControllerErrorEvent {
    public ConnectionErrorEvent(Controller source) {
        super(source);
    }

    public ConnectionErrorEvent(Controller source, String reason) {
        super(source, reason);
    }
}
