package javax.media;

public class MediaTimeSetEvent extends ControllerEvent {
    private final Time mediaTime;

    public MediaTimeSetEvent(Controller source, Time mediaTime) {
        super(source);
        this.mediaTime = mediaTime;
    }

    public Time getMediaTime() {
        return mediaTime;
    }

    public String toString() {
        return getClass().getName() + "[source=" + getSource() + ",mediaTime=" + mediaTime + "]";
    }
}
