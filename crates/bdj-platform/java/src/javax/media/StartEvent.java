package javax.media;

public class StartEvent extends TransitionEvent {
    private final Time mediaTime;
    private final Time tbTime;

    public StartEvent(Controller source, int previous, int current, int target, Time mediaTime, Time tbTime) {
        super(source, previous, current, target);
        this.mediaTime = mediaTime;
        this.tbTime = tbTime;
    }

    public Time getMediaTime() {
        return mediaTime;
    }

    public Time getTimeBaseTime() {
        return tbTime;
    }

    public String toString() {
        return getClass().getName() + "[source=" + getSource() + ",mediaTime=" + mediaTime + ",tbTime=" + tbTime + "]";
    }
}
