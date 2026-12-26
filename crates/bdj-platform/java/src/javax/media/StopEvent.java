package javax.media;

public class StopEvent extends TransitionEvent {
    private final Time mediaTime;

    public StopEvent(Controller source, int previous, int current, int target, Time mediaTime) {
        super(source, previous, current, target);
        this.mediaTime = mediaTime;
    }

    public Time getMediaTime() {
        return mediaTime;
    }

    public String toString() {
        return getClass().getName() + "[source=" + getSource() + ",mediaTime=" + mediaTime + "]";
    }
}
