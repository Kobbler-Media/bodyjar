package javax.media;

public class ResourceUnavailableEvent extends ControllerErrorEvent {
    public ResourceUnavailableEvent(Controller source) {
        super(source);
    }

    public ResourceUnavailableEvent(Controller source, String reason) {
        super(source, reason);
    }
}
